//! Журнал действий: запись события и просмотр администратором.

use std::fmt;

use axum::{Json, extract::State};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, QueryBuilder};
use utoipa::{IntoParams, ToSchema};

use crate::AppState;
use crate::auth::AdminAccess;
use crate::error::{ApiError, ErrorCode, ErrorResponse};
use crate::extract::ApiQuery;

/// Все события журнала. Название для экрана задаётся в `frontend/src/audit.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum AuditAction {
    #[serde(rename = "auth.register")]
    Register,
    #[serde(rename = "auth.login")]
    Login,
    #[serde(rename = "auth.login_failed")]
    LoginFailed,
    #[serde(rename = "auth.logout")]
    Logout,
    #[serde(rename = "auth.refresh")]
    Refresh,
    #[serde(rename = "auth.refresh_reuse")]
    RefreshReuse,
    #[serde(rename = "auth.password_change")]
    PasswordChange,
    #[serde(rename = "auth.password_reset")]
    PasswordReset,
    #[serde(rename = "access.denied")]
    AccessDenied,
    #[serde(rename = "user.create")]
    UserCreate,
    #[serde(rename = "user.update")]
    UserUpdate,
    #[serde(rename = "supplier.update")]
    SupplierUpdate,
    #[serde(rename = "supplier.decision")]
    SupplierDecision,
}

impl fmt::Display for AuditAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

/// К чему относится событие.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuditObject {
    Auth,
    RefreshToken,
    /// Адрес, к которому не пустили.
    Http,
    User,
    Supplier,
}

impl fmt::Display for AuditObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

/// Пишет событие в транзакции вызывающего: нет записи в журнале, нет и действия.
pub async fn record(
    conn: &mut sqlx::PgConnection,
    actor_id: Option<i64>,
    action: AuditAction,
    object: AuditObject,
    object_id: Option<&str>,
    ip: Option<&str>,
    details: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_log (actor_id, action, object_type, object_id, ip, details) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(actor_id)
    .bind(action.to_string())
    .bind(object.to_string())
    .bind(object_id)
    .bind(ip)
    .bind(details)
    .execute(conn)
    .await
    .map(|_| ())
}

const PAGE_SIZE: usize = 50;

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct AuditQuery {
    /// Кто сделал: номер пользователя.
    actor: Option<i64>,
    action: Option<AuditAction>,
    object_type: Option<AuditObject>,
    object_id: Option<String>,
    /// Первый день включительно, время Казахстана (UTC+5).
    #[param(value_type = Option<String>, format = Date)]
    from: Option<NaiveDate>,
    /// Последний день включительно, время Казахстана (UTC+5).
    #[param(value_type = Option<String>, format = Date)]
    to: Option<NaiveDate>,
    /// Показать продления сессии. Без этого они скрыты, если не выбраны в `action`.
    #[serde(default)]
    refreshes: bool,
    /// Следующая страница: записи старше этого номера, значение `next` прошлого ответа.
    before: Option<i64>,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct AuditEvent {
    id: i64,
    #[schema(value_type = String, format = DateTime)]
    #[serde(serialize_with = "crate::admin::rfc3339")]
    at: chrono::DateTime<chrono::Utc>,
    /// Пусто, если автор неизвестен, например при входе с чужим email.
    actor_id: Option<i64>,
    actor_name: Option<String>,
    actor_email: Option<String>,
    #[schema(value_type = AuditAction)]
    action: String,
    #[schema(value_type = AuditObject)]
    object_type: String,
    object_id: Option<String>,
    /// Нынешнее имя пользователя или название компании.
    object_name: Option<String>,
    ip: Option<String>,
    #[schema(value_type = Object)]
    details: serde_json::Value,
}

#[derive(Serialize, ToSchema)]
pub struct AuditPage {
    items: Vec<AuditEvent>,
    /// Значение `before` для следующей страницы. Пусто, если записей больше нет.
    next: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/api/admin/audit",
    tag = "admin",
    summary = "Журнал действий",
    params(AuditQuery),
    responses(
        (status = 200, description = "События, новые сверху", body = AuditPage),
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
    ApiQuery(filter): ApiQuery<AuditQuery>,
) -> Result<Json<AuditPage>, ApiError> {
    // Даты вне этих лет PostgreSQL может не вместить.
    let mut days = filter.from.iter().chain(filter.to.iter());
    if days.any(|day| !(2000..=2100).contains(&day.year())) {
        return Err(ErrorCode::BadRequest.into());
    }

    // Имя объекта ищется только для строк страницы, а не для всего журнала.
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT a.id, a.at, a.actor_id, u.full_name AS actor_name, u.email AS actor_email, \
         a.action, a.object_type, a.object_id, a.ip, a.details, \
         CASE a.object_type \
           WHEN 'user' THEN (SELECT full_name FROM users WHERE id = a.object_id::bigint) \
           WHEN 'supplier' THEN (SELECT name FROM suppliers WHERE id = a.object_id::bigint) \
         END AS object_name \
         FROM audit_log a LEFT JOIN users u ON u.id = a.actor_id WHERE true",
    );
    if let Some(actor) = filter.actor {
        query.push(" AND a.actor_id = ").push_bind(actor);
    }
    if let Some(action) = filter.action {
        query.push(" AND a.action = ").push_bind(action.to_string());
    } else if !filter.refreshes {
        query
            .push(" AND a.action <> ")
            .push_bind(AuditAction::Refresh.to_string());
    }
    if let Some(object) = filter.object_type {
        query
            .push(" AND a.object_type = ")
            .push_bind(object.to_string());
    }
    if let Some(object_id) = filter.object_id {
        query.push(" AND a.object_id = ").push_bind(object_id);
    }
    if let Some(from) = filter.from {
        query
            .push(" AND a.at >= ")
            .push_bind(from)
            .push("::date::timestamp AT TIME ZONE interval '5 hours'");
    }
    if let Some(to) = filter.to {
        query
            .push(" AND a.at < (")
            .push_bind(to)
            .push("::date + 1)::timestamp AT TIME ZONE interval '5 hours'");
    }
    if let Some(before) = filter.before {
        query.push(" AND a.id < ").push_bind(before);
    }
    // Лишняя строка показывает, есть ли следующая страница.
    query
        .push(" ORDER BY a.id DESC LIMIT ")
        .push_bind(PAGE_SIZE as i64 + 1);

    let mut items: Vec<AuditEvent> = query.build_query_as().fetch_all(&state.pool).await?;
    let has_more = items.len() > PAGE_SIZE;
    items.truncate(PAGE_SIZE);
    let next = items.last().filter(|_| has_more).map(|event| event.id);
    Ok(Json(AuditPage { items, next }))
}
