use crate::AppState;
use crate::auth::{ManagerAccess, ManagerOrAdminAccess, SupplierAccess};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Serialize)]
struct SupplierView {
    id: i64,
    name: Option<String>,
    bin: Option<String>,
    address: String,
    phone: String,
    contact_person: String,
    status: String,
}

#[derive(Deserialize)]
pub struct SupplierProfileUpdate {
    name: String,
    bin: String,
    address: Option<String>,
    phone: Option<String>,
    contact_person: Option<String>,
}

#[derive(Deserialize)]
pub struct SupplierDecision {
    status: String,
    reason: String,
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
    let old_status: String =
        match sqlx::query_scalar("SELECT status FROM suppliers WHERE user_id=$1 FOR UPDATE")
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(v)) => v,
            Ok(None) => {
                return (
                StatusCode::NOT_FOUND,
                Json(
                    serde_json::json!({"code":"NOT_FOUND","message":"supplier profile not found"}),
                ),
            )
                .into_response();
            }
            Err(_) => return database_error(),
        };
    let status = match old_status.as_str() {
        "incomplete" | "accredited" | "rejected" => "pending",
        other => other,
    };
    let result=sqlx::query("UPDATE suppliers SET name=$1,bin=$2,address=$3,phone=$4,contact_person=$5,status=$6,decision_reason=NULL,decided_by=NULL,decided_at=NULL WHERE user_id=$7")
        .bind(body.name.trim()).bind(body.bin.trim()).bind(body.address.unwrap_or_default()).bind(body.phone.unwrap_or_default()).bind(body.contact_person.unwrap_or_default()).bind(status).bind(user.id).execute(&mut *tx).await;
    match result {
        Ok(_) => {}
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return (
                StatusCode::CONFLICT,
                Json(serde_json::json!({"code":"CONFLICT","message":"BIN already exists"})),
            )
                .into_response();
        }
        Err(_) => return database_error(),
    }
    if tx.commit().await.is_err() {
        return database_error();
    }
    if let Ok(mut conn) = state.pool.acquire().await {
        let _ = crate::audit::record(
            &mut conn,
            Some(user.id),
            "supplier.profile.changed",
            "supplier",
            None,
            crate::auth::ip(&headers).as_deref(),
            serde_json::json!({"status":status}),
        )
        .await;
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({"ok":true,"status":status})),
    )
        .into_response()
}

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
    if !matches!(body.status.as_str(), "accredited" | "rejected" | "blocked") {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({"code":"CONFLICT","message":"invalid status transition"})),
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
    let row = sqlx::query("SELECT status FROM suppliers WHERE id=$1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .ok()
        .flatten();
    let Some(row) = row else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"code":"NOT_FOUND","message":"supplier not found"})),
        )
            .into_response();
    };
    let current: String = row.try_get("status").unwrap_or_default();
    let valid = matches!(
        (current.as_str(), body.status.as_str()),
        ("pending", "accredited")
            | ("pending", "rejected")
            | ("accredited", "blocked")
            | ("blocked", "accredited")
            | ("rejected", "pending")
    );
    if !valid {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({"code":"CONFLICT","message":"invalid status transition"})),
        )
            .into_response();
    }
    let r=sqlx::query("UPDATE suppliers SET status=$1,decision_reason=$2,decided_by=$3,decided_at=now() WHERE id=$4")
        .bind(&body.status).bind(body.reason.trim()).bind(user.id).bind(id).execute(&mut *tx).await;
    if r.is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
        )
            .into_response();
    }
    tx.commit().await.ok();
    if let Ok(mut conn) = state.pool.acquire().await {
        let _ = crate::audit::record(
            &mut conn,
            Some(user.id),
            "supplier.decision",
            "supplier",
            Some(&id.to_string()),
            crate::auth::ip(&headers).as_deref(),
            serde_json::json!({"status":body.status,"reason":body.reason.trim()}),
        )
        .await;
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({"ok":true,"status":body.status})),
    )
        .into_response()
}
