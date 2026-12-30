use crate::AppState;
use crate::auth::{ManagerAccess, ManagerOrAdminAccess, SupplierAccess};
use crate::openapi::ErrorResponse;
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

use serde::{Deserialize, Serialize};
use sqlx::Row;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct SupplierView {
    id: i64,
    name: Option<String>,
    bin: Option<String>,
    address: String,
    phone: String,
    contact_person: String,
    status: String,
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

fn row_view(row: &sqlx::postgres::PgRow) -> Result<SupplierView, sqlx::Error> {
    Ok(SupplierView {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        bin: row.try_get("bin")?,
        address: row.try_get("address")?,
        phone: row.try_get("phone")?,
        contact_person: row.try_get("contact_person")?,
        status: row.try_get("status")?,
    })
}

fn database_error() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
    )
        .into_response()
}

fn conflict(message: &str) -> Response {
    (
        StatusCode::CONFLICT,
        Json(serde_json::json!({"code":"CONFLICT","message":message})),
    )
        .into_response()
}

fn supplier_not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({"code":"NOT_FOUND","message":"supplier not found"})),
    )
        .into_response()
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn profile(State(state): State<AppState>, access: SupplierAccess) -> Response {
    let user = access.0;
    let row = sqlx::query(
        "SELECT id,name,bin,address,phone,contact_person,status FROM suppliers WHERE user_id=$1",
    )
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await;
    match row {
        Ok(Some(row)) => match row_view(&row) {
            Ok(v) => (StatusCode::OK, Json(v)).into_response(),
            Err(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
            )
                .into_response(),
        },
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"code":"NOT_FOUND","message":"supplier profile not found"})),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
        )
            .into_response(),
    }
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn update_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: SupplierAccess,
    Json(body): Json<SupplierProfileUpdate>,
) -> Response {
    let user = access.0;
    if body.name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({"code":"VALIDATION_ERROR","message":"company name is required"}),
            ),
        )
            .into_response();
    }
    if body.bin.len() != 12 || !body.bin.chars().all(|c| c.is_ascii_digit()) {
        return (StatusCode::BAD_REQUEST,Json(serde_json::json!({"code":"VALIDATION_ERROR","message":"BIN must contain 12 digits"}))).into_response();
    }

    let mut tx = match state.pool.begin().await {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
            )
                .into_response();
        }
    };
    let current =
        match sqlx::query("SELECT id,status,name,bin FROM suppliers WHERE user_id=$1 FOR UPDATE")
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(row)) => row,
            Ok(None) => return supplier_not_found(),
            Err(_) => return database_error(),
        };
    let (Ok(id), Ok(old_status), Ok(old_name), Ok(old_bin)) = (
        current.try_get::<i64, _>("id"),
        current.try_get::<String, _>("status"),
        current.try_get::<Option<String>, _>("name"),
        current.try_get::<Option<String>, _>("bin"),
    ) else {
        return database_error();
    };
    let (name, bin) = (body.name.trim(), body.bin.as_str());
    let company_changed = old_name.as_deref() != Some(name) || old_bin.as_deref() != Some(bin);
    let status = match old_status.as_str() {
        "blocked" => return conflict("blocked profile cannot be edited"),
        "incomplete" | "rejected" => "pending",
        "accredited" if company_changed => "pending",
        other => other,
    };
    // Прежнее решение снимается только вместе со статусом, к которому оно относилось.
    let result = sqlx::query(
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
    .await;
    match result {
        Ok(_) => {}
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return conflict("BIN already exists");
        }
        Err(_) => return database_error(),
    }
    if crate::audit::record(
        &mut tx,
        Some(user.id),
        "supplier.update",
        "supplier",
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "status": {"from": old_status, "to": status},
            "company_changed": company_changed,
        }),
    )
    .await
    .is_err()
        || tx.commit().await.is_err()
    {
        return database_error();
    }
    (
        StatusCode::OK,
        Json(SupplierStatusResponse {
            ok: true,
            status: status.to_string(),
        }),
    )
        .into_response()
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn list_suppliers(
    State(state): State<AppState>,
    _access: ManagerOrAdminAccess,
) -> Response {
    let rows = sqlx::query(
        "SELECT id,name,bin,address,phone,contact_person,status FROM suppliers ORDER BY id",
    )
    .fetch_all(&state.pool)
    .await;
    match rows {
        Ok(rows) => match rows.iter().map(row_view).collect::<Result<Vec<_>, _>>() {
            Ok(out) => (StatusCode::OK, Json(out)).into_response(),
            Err(_) => database_error(),
        },
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
        )
            .into_response(),
    }
}

#[utoipa::path(
    get,
    path = "/api/suppliers/{id}",
    tag = "suppliers",
    summary = "Карточка поставщика",
    params(("id" = i64, Path, description = "Поставщик")),
    responses(
        (status = 200, description = "Поставщик", body = SupplierView),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn supplier_detail(
    State(state): State<AppState>,
    _access: ManagerOrAdminAccess,
    Path(id): Path<i64>,
) -> Response {
    let row = sqlx::query(
        "SELECT id,name,bin,address,phone,contact_person,status FROM suppliers WHERE id=$1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await;
    match row {
        Ok(Some(row)) => match row_view(&row) {
            Ok(v) => (StatusCode::OK, Json(v)).into_response(),
            Err(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
            )
                .into_response(),
        },
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"code":"NOT_FOUND","message":"supplier not found"})),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
        )
            .into_response(),
    }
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn decide(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: ManagerAccess,
    Path(id): Path<i64>,
    Json(body): Json<SupplierDecision>,
) -> Response {
    let user = access.0;
    if body.reason.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"code":"VALIDATION_ERROR","message":"reason is required"})),
        )
            .into_response();
    }

    let mut tx = match state.pool.begin().await {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
            )
                .into_response();
        }
    };
    let current: String =
        match sqlx::query_scalar("SELECT status FROM suppliers WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(v)) => v,
            Ok(None) => return supplier_not_found(),
            Err(_) => return database_error(),
        };
    let valid = matches!(
        (current.as_str(), body.status.as_str()),
        ("pending", "accredited" | "rejected")
            | ("accredited", "blocked")
            | ("blocked", "accredited")
    );
    if !valid {
        return conflict("invalid status transition");
    }
    let updated = sqlx::query(
        "UPDATE suppliers SET status=$1,decision_reason=$2,decided_by=$3,decided_at=now() \
         WHERE id=$4",
    )
    .bind(&body.status)
    .bind(body.reason.trim())
    .bind(user.id)
    .bind(id)
    .execute(&mut *tx)
    .await;
    if updated.is_err()
        || crate::audit::record(
            &mut tx,
            Some(user.id),
            "supplier.decision",
            "supplier",
            Some(&id.to_string()),
            crate::auth::ip(&headers).as_deref(),
            serde_json::json!({
                "status": {"from": current, "to": body.status},
                "reason": body.reason.trim(),
            }),
        )
        .await
        .is_err()
        || tx.commit().await.is_err()
    {
        return database_error();
    }
    (
        StatusCode::OK,
        Json(SupplierStatusResponse {
            ok: true,
            status: body.status,
        }),
    )
        .into_response()
}
