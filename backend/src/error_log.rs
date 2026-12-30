//! Журнал сбоев. Запись идёт в фоне: сбой журнала не должен добавить второй сбой.

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use tokio::{sync::mpsc, task::JoinHandle};
use uuid::Uuid;

use crate::error::{ErrorCode, is_unavailable};

/// Сколько сбоев ждут базу. Лишние остаются только в выводе контейнера.
const QUEUE_SIZE: usize = 1000;
const CAUSE_MAX_CHARS: usize = 2000;
const RETRY_FIRST: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);

/// Номер обращения: его видит пользователь, по нему ищут причину.
fn new_request_id() -> String {
    Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(8)
        .collect()
}

/// Сведения о запросе для журнала сбоев. Строки запроса, заголовков и тела здесь нет.
#[derive(Debug)]
pub struct RequestContext {
    pub id: String,
    method: String,
    path: String,
    user_id: OnceLock<i64>,
}

impl RequestContext {
    pub fn new(method: &str, path: &str) -> Arc<Self> {
        Arc::new(Self {
            id: new_request_id(),
            method: method.to_string(),
            path: path.to_string(),
            user_id: OnceLock::new(),
        })
    }

    pub fn set_user(&self, user_id: i64) {
        self.user_id.get_or_init(|| user_id);
    }
}

#[derive(Debug)]
struct Failure {
    request_id: String,
    occurred_at: DateTime<Utc>,
    source: &'static str,
    code: String,
    method: Option<String>,
    path: Option<String>,
    user_id: Option<i64>,
    cause: String,
}

#[derive(Clone)]
pub struct ErrorLog {
    queue: mpsc::Sender<Failure>,
}

impl ErrorLog {
    /// Запускает фоновую запись. Она заканчивается, когда удалена последняя копия `ErrorLog`.
    pub fn start(pool: PgPool) -> Self {
        Self::start_with_writer(pool).0
    }

    /// То же, но отдаёт и задачу записи: при остановке её нужно дождаться.
    pub fn start_with_writer(pool: PgPool) -> (Self, JoinHandle<()>) {
        let (queue, mut failures) = mpsc::channel(QUEUE_SIZE);
        let writer = tokio::spawn(async move {
            while let Some(failure) = failures.recv().await {
                save(&pool, &failure).await;
            }
        });
        (Self { queue }, writer)
    }

    pub fn request_failed(&self, request: &RequestContext, code: ErrorCode, cause: &str) {
        self.record(Failure {
            request_id: request.id.clone(),
            occurred_at: Utc::now(),
            source: "api",
            code: code.to_string(),
            method: Some(request.method.clone()),
            path: Some(request.path.clone()),
            user_id: request.user_id.get().copied(),
            cause: clean(cause),
        });
    }

    pub fn scheduler_failed(&self, code: ErrorCode, cause: &str) {
        self.record(Failure {
            request_id: new_request_id(),
            occurred_at: Utc::now(),
            source: "scheduler",
            code: code.to_string(),
            method: None,
            path: None,
            user_id: None,
            cause: clean(cause),
        });
    }

    /// Сразу пишет в вывод контейнера и ставит в очередь, ничего не ожидая.
    fn record(&self, failure: Failure) {
        tracing::error!(
            request_id = failure.request_id,
            source = failure.source,
            code = failure.code,
            method = failure.method,
            path = failure.path,
            user_id = failure.user_id,
            cause = failure.cause,
            "failure"
        );
        if let Err(error) = self.queue.try_send(failure) {
            tracing::error!(%error, "failure was not queued for error_log");
        }
    }
}

/// Нулевой символ PostgreSQL не хранит, а длинный текст не нужен.
fn clean(cause: &str) -> String {
    let visible = cause.chars().filter(|c| *c != '\0');
    visible.take(CAUSE_MAX_CHARS).collect()
}

/// Пока база недоступна, повторяет запись. Другую ошибку повтор не исправит.
async fn save(pool: &PgPool, failure: &Failure) {
    let mut delay = RETRY_FIRST;
    loop {
        match insert(pool, failure).await {
            Ok(()) => return,
            Err(error) if is_unavailable(&error) && !pool.is_closed() => {
                tokio::time::sleep(delay).await;
                delay = delay.saturating_mul(2).min(RETRY_MAX);
            }
            Err(error) => {
                let request_id = &failure.request_id;
                tracing::error!(%error, request_id, "failure was not saved to error_log");
                return;
            }
        }
    }
}

async fn insert(pool: &PgPool, failure: &Failure) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO error_log \
         (request_id,occurred_at,source,code,method,path,user_id,cause,app_version) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(&failure.request_id)
    .bind(failure.occurred_at)
    .bind(failure.source)
    .bind(&failure.code)
    .bind(&failure.method)
    .bind(&failure.path)
    .bind(failure.user_id)
    .bind(&failure.cause)
    .bind(env!("CARGO_PKG_VERSION"))
    .execute(pool)
    .await
    .map(|_| ())
}

/// Удаляет записи старше срока и возвращает их число.
pub async fn purge(pool: &PgPool, retention_days: i32) -> Result<u64, sqlx::Error> {
    sqlx::query("DELETE FROM error_log WHERE occurred_at < now() - make_interval(days => $1)")
        .bind(retention_days)
        .execute(pool)
        .await
        .map(|result| result.rows_affected())
}
