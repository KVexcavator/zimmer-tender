//! Журнал сбоев: запись и просмотр администратором. Запись идёт в фоне: сбой журнала не должен добавить второй сбой.

use std::{
    fmt,
    sync::{Arc, OnceLock},
    time::Duration,
};

use axum::{Json, extract::State};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, QueryBuilder};
use tokio::{sync::mpsc, task::JoinHandle};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::AppState;
use crate::auth::AdminAccess;
use crate::error::{ApiError, ErrorCode, ErrorResponse, is_unavailable};
use crate::extract::ApiQuery;
use crate::listing::{Page, push_page, push_period};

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

/// Где случился сбой.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorSource {
    Api,
    Scheduler,
}

impl fmt::Display for ErrorSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

#[derive(Debug)]
struct Failure {
    request_id: String,
    occurred_at: DateTime<Utc>,
    source: ErrorSource,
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
            source: ErrorSource::Api,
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
            source: ErrorSource::Scheduler,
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
            source = %failure.source,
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
    .bind(failure.source.to_string())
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

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct ErrorQuery {
    /// Номер обращения целиком.
    request_id: Option<String>,
    source: Option<ErrorSource>,
    code: Option<ErrorCode>,
    /// Первый день включительно, время Казахстана (UTC+5).
    #[param(value_type = Option<String>, format = Date)]
    from: Option<NaiveDate>,
    /// Последний день включительно, время Казахстана (UTC+5).
    #[param(value_type = Option<String>, format = Date)]
    to: Option<NaiveDate>,
    /// Следующая страница: записи старше этого номера, значение `next` прошлого ответа.
    before: Option<i64>,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct ErrorEvent {
    id: i64,
    /// Номер обращения, который видел пользователь.
    request_id: String,
    #[schema(value_type = String, format = DateTime)]
    #[serde(serialize_with = "crate::admin::rfc3339")]
    occurred_at: DateTime<Utc>,
    #[schema(value_type = ErrorSource)]
    source: String,
    #[schema(value_type = ErrorCode)]
    code: String,
    method: Option<String>,
    path: Option<String>,
    /// Пусто, если пользователь не вошёл или сбой случился раньше проверки входа.
    user_id: Option<i64>,
    user_name: Option<String>,
    user_email: Option<String>,
    cause: String,
    app_version: String,
}

#[utoipa::path(
    get,
    path = "/api/admin/errors",
    tag = "admin",
    summary = "Журнал сбоев",
    params(ErrorQuery),
    responses(
        (status = 200, description = "Сбои, последние записанные сверху", body = Page<ErrorEvent>),
        (status = 400, description = "Неверный фильтр", body = ErrorResponse),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере", body = ErrorResponse),
        (status = 503, description = "Временно недоступно", body = ErrorResponse)
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _access: AdminAccess,
    ApiQuery(filter): ApiQuery<ErrorQuery>,
) -> Result<Json<Page<ErrorEvent>>, ApiError> {
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT e.id, e.request_id, e.occurred_at, e.source, e.code, e.method, e.path, \
         e.user_id, u.full_name AS user_name, u.email AS user_email, e.cause, e.app_version \
         FROM error_log e LEFT JOIN users u ON u.id = e.user_id WHERE true",
    );
    if let Some(request_id) = filter.request_id {
        query.push(" AND e.request_id = ").push_bind(request_id);
    }
    if let Some(source) = filter.source {
        query.push(" AND e.source = ").push_bind(source.to_string());
    }
    if let Some(code) = filter.code {
        query.push(" AND e.code = ").push_bind(code.to_string());
    }
    push_period(&mut query, "e.occurred_at", filter.from, filter.to)?;
    push_page(&mut query, "e.id", filter.before);

    let items = query.build_query_as().fetch_all(&state.pool).await?;
    Ok(Json(Page::new(items, |event: &ErrorEvent| event.id)))
}
