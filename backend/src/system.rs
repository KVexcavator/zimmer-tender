//! Состояние системы для администратора. Открытая проверка для Docker: `/api/health`.

use axum::{Json, extract::State};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::AppState;
use crate::auth::AdminAccess;
use crate::error::{ApiError, ErrorResponse};

/// Планировщик отмечается раз в минуту. Две пропущенные отметки значат, что он не работает.
const SCHEDULER_SILENCE_SECS: f64 = 150.0;

/// Отмечает, что планировщик жив. Время берётся у базы, как и при проверке.
pub async fn scheduler_beat(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO service_heartbeats (service, at) VALUES ('scheduler', now()) \
         ON CONFLICT (service) DO UPDATE SET at = EXCLUDED.at",
    )
    .execute(pool)
    .await
    .map(|_| ())
}

/// Базы здесь нет среди проверок: без неё нельзя проверить права, и ответом будет `503`.
#[derive(Serialize, ToSchema)]
pub struct SystemStatus {
    /// Версия приложения.
    app_version: &'static str,
    /// Версия PostgreSQL.
    db_version: String,
    storage_ok: bool,
    scheduler_ok: bool,
    /// Последняя отметка планировщика. Пусто, если он ещё не запускался.
    #[schema(value_type = Option<String>, format = DateTime)]
    scheduler_seen_at: Option<String>,
    /// Сколько сбоев записано за последние 24 часа.
    failures_last_day: i64,
}

#[derive(sqlx::FromRow)]
struct DbStatus {
    db_version: String,
    scheduler_seen_at: Option<DateTime<Utc>>,
    scheduler_ok: bool,
    failures_last_day: i64,
}

#[utoipa::path(
    get,
    path = "/api/admin/system",
    tag = "admin",
    summary = "Подробное состояние системы",
    responses(
        (status = 200, description = "Состояние каждой части", body = SystemStatus),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере", body = ErrorResponse),
        (status = 503, description = "База недоступна", body = ErrorResponse)
    )
)]
pub async fn status(
    State(state): State<AppState>,
    _access: AdminAccess,
) -> Result<Json<SystemStatus>, ApiError> {
    let from_db = sqlx::query_as::<_, DbStatus>(
        "SELECT split_part(current_setting('server_version'), ' ', 1) AS db_version, \
         b.at AS scheduler_seen_at, \
         COALESCE(b.at > now() - make_interval(secs => $1), false) AS scheduler_ok, \
         (SELECT COUNT(*) FROM error_log WHERE occurred_at > now() - interval '24 hours') \
           AS failures_last_day \
         FROM (SELECT 1) one LEFT JOIN service_heartbeats b ON b.service = 'scheduler'",
    )
    .bind(SCHEDULER_SILENCE_SECS)
    .fetch_one(&state.pool);
    let (from_db, storage_ok) = tokio::join!(from_db, state.storage.is_available());
    let from_db = from_db?;

    Ok(Json(SystemStatus {
        app_version: env!("CARGO_PKG_VERSION"),
        db_version: from_db.db_version,
        storage_ok,
        scheduler_ok: from_db.scheduler_ok,
        scheduler_seen_at: from_db.scheduler_seen_at.map(|at| at.to_rfc3339()),
        failures_last_day: from_db.failures_last_day,
    }))
}
