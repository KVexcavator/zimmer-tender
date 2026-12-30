use crate::AppState;
use crate::audit::{AuditAction, AuditObject};
use crate::auth::{ManagerAccess, ManagerOrAdminAccess, SupplierAccess};
use crate::error::{ApiError, ErrorCode, ErrorResponse, FieldCode, FieldErrors};
use crate::extract::{ApiJson, ApiPath};
use axum::{Json, extract::State, http::HeaderMap};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct SupplierView {
    id: i64,
    name: Option<String>,
    bin: Option<String>,
    address: String,
    phone: String,
    contact_person: String,
    status: String,
    /// Причина последнего решения менеджера.
    decision_reason: Option<String>,
    /// Имя и email того, кто зарегистрировал поставщика.
    user_name: String,
    user_email: String,
}

#[derive(Deserialize, ToSchema)]
pub struct SupplierProfileUpdate {
    name: String,
    bin: String,
    address: Option<String>,
    phone: Option<String>,
    contact_person: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct SupplierDecision {
    status: String,
    reason: String,
}

#[derive(Serialize, ToSchema)]
pub struct SupplierStatusResponse {
    ok: bool,
    status: String,
}

pub(crate) const BIN_LENGTH: usize = 12;

macro_rules! select_view {
    () => {
        "SELECT s.id,s.name,s.bin,s.address,s.phone,s.contact_person,s.status,s.decision_reason, \
         u.full_name AS user_name,u.email AS user_email \
         FROM suppliers s JOIN users u ON u.id=s.user_id"
    };
}

#[utoipa::path(
    get,
    path = "/api/supplier/profile",
    tag = "supplier",
    summary = "Свой профиль",
    responses(
        (status = 200, description = "Профиль", body = SupplierView),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn profile(
    State(state): State<AppState>,
    access: SupplierAccess,
) -> Result<Json<SupplierView>, ApiError> {
    let supplier: Option<SupplierView> =
        sqlx::query_as(concat!(select_view!(), " WHERE s.user_id=$1"))
            .bind(access.0.id)
            .fetch_optional(&state.pool)
            .await?;
    Ok(Json(supplier.ok_or(ErrorCode::SupplierNotFound)?))
}

#[utoipa::path(
    put,
    path = "/api/supplier/profile",
    tag = "supplier",
    summary = "Правка своего профиля",
    request_body = SupplierProfileUpdate,
    responses(
        (status = 200, description = "Профиль сохранён", body = SupplierStatusResponse),
        (status = 400, description = "Ошибка в данных", body = ErrorResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 409, description = "БИН занят или поставщик заблокирован", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn update_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: SupplierAccess,
    ApiJson(body): ApiJson<SupplierProfileUpdate>,
) -> Result<Json<SupplierStatusResponse>, ApiError> {
    let user = access.0;
    let mut errors = FieldErrors::default();
    errors.filled("name", &body.name);
    let bin_valid = body.bin.len() == BIN_LENGTH && body.bin.chars().all(|c| c.is_ascii_digit());
    errors.require(bin_valid, "bin", FieldCode::BinFormat);
    errors.finish()?;

    let mut tx = state.pool.begin().await?;
    let current: Option<(i64, String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT id,status,name,bin FROM suppliers WHERE user_id=$1 FOR UPDATE")
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await?;
    let (id, old_status, old_name, old_bin) = current.ok_or(ErrorCode::SupplierNotFound)?;
    let (name, bin) = (body.name.trim(), body.bin.as_str());
    let company_changed = old_name.as_deref() != Some(name) || old_bin.as_deref() != Some(bin);
    let status = match old_status.as_str() {
        "blocked" => return Err(ErrorCode::ProfileBlocked.into()),
        "incomplete" | "rejected" => "pending",
        "accredited" if company_changed => "pending",
        other => other,
    };
    // Прежнее решение снимается только вместе со статусом, к которому оно относилось.
    sqlx::query(
        "UPDATE suppliers SET name=$1,bin=$2,address=$3,phone=$4,contact_person=$5,status=$6, \
         decision_reason=CASE WHEN status=$6 THEN decision_reason END, \
         decided_by=CASE WHEN status=$6 THEN decided_by END, \
         decided_at=CASE WHEN status=$6 THEN decided_at END \
         WHERE user_id=$7",
    )
    .bind(name)
    .bind(bin)
    .bind(body.address.unwrap_or_default())
    .bind(body.phone.unwrap_or_default())
    .bind(body.contact_person.unwrap_or_default())
    .bind(status)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    crate::audit::record(
        &mut tx,
        Some(user.id),
        AuditAction::SupplierUpdate,
        AuditObject::Supplier,
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "status": {"from": old_status, "to": status},
            "company_changed": company_changed,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(SupplierStatusResponse {
        ok: true,
        status: status.to_string(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/suppliers",
    tag = "suppliers",
    summary = "Список поставщиков",
    responses(
        (status = 200, description = "Поставщики", body = [SupplierView]),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn list_suppliers(
    State(state): State<AppState>,
    _access: ManagerOrAdminAccess,
) -> Result<Json<Vec<SupplierView>>, ApiError> {
    let suppliers = sqlx::query_as(concat!(select_view!(), " ORDER BY s.id"))
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(suppliers))
}

#[utoipa::path(
    get,
    path = "/api/suppliers/{id}",
    tag = "suppliers",
    summary = "Карточка поставщика",
    params(("id" = i64, Path, description = "Поставщик")),
    responses(
        (status = 400, description = "Неверный номер в адресе", body = ErrorResponse),
        (status = 200, description = "Поставщик", body = SupplierView),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn supplier_detail(
    State(state): State<AppState>,
    _access: ManagerOrAdminAccess,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<SupplierView>, ApiError> {
    let supplier: Option<SupplierView> = sqlx::query_as(concat!(select_view!(), " WHERE s.id=$1"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    Ok(Json(supplier.ok_or(ErrorCode::SupplierNotFound)?))
}

#[utoipa::path(
    post,
    path = "/api/suppliers/{id}/decision",
    tag = "suppliers",
    summary = "Решение менеджера",
    params(("id" = i64, Path, description = "Поставщик")),
    request_body = SupplierDecision,
    responses(
        (status = 200, description = "Статус изменён", body = SupplierStatusResponse),
        (status = 400, description = "Ошибка в данных", body = ErrorResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 409, description = "Недопустимый переход статуса", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn decide(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: ManagerAccess,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<SupplierDecision>,
) -> Result<Json<SupplierStatusResponse>, ApiError> {
    let user = access.0;
    let reason = body.reason.trim();
    let mut errors = FieldErrors::default();
    errors.filled("reason", reason);
    errors.finish()?;

    let mut tx = state.pool.begin().await?;
    let current: String = sqlx::query_scalar("SELECT status FROM suppliers WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ErrorCode::SupplierNotFound)?;
    let valid = matches!(
        (current.as_str(), body.status.as_str()),
        ("pending", "accredited" | "rejected")
            | ("accredited", "blocked")
            | ("blocked", "accredited")
    );
    if !valid {
        return Err(ErrorCode::StatusChanged.into());
    }
    sqlx::query(
        "UPDATE suppliers SET status=$1,decision_reason=$2,decided_by=$3,decided_at=now() \
         WHERE id=$4",
    )
    .bind(&body.status)
    .bind(reason)
    .bind(user.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    crate::audit::record(
        &mut tx,
        Some(user.id),
        AuditAction::SupplierDecision,
        AuditObject::Supplier,
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "status": {"from": current, "to": body.status},
            "reason": reason,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(SupplierStatusResponse {
        ok: true,
        status: body.status,
    }))
}
