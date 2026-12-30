use crate::AppState;
use crate::auth::AdminAccess;
use crate::openapi::ErrorResponse;
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

// `supplier` появляется только через регистрацию вместе с профилем поставщика.
const ASSIGNABLE_ROLES: [&str; 4] = ["admin", "manager", "expert", "approver"];
const ROLE_MESSAGE: &str = "role must be one of: admin, manager, expert, approver";

#[derive(Serialize, ToSchema)]
pub struct UserView {
    id: i64,
    email: String,
    full_name: String,
    role: String,
    is_active: bool,
    must_change_password: bool,
    created_at: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateUserRequest {
    email: String,
    password: String,
    full_name: String,
    role: String,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateUserRequest {
    email: Option<String>,
    full_name: Option<String>,
    role: Option<String>,
    is_active: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct TemporaryPasswordResponse {
    /// Показывается один раз, в базе хранится только хеш.
    temporary_password: String,
}

fn row_to_user(row: &sqlx::postgres::PgRow) -> Result<UserView, sqlx::Error> {
    let created_at: chrono::DateTime<chrono::Utc> = row.try_get("created_at")?;
    Ok(UserView {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        full_name: row.try_get("full_name")?,
        role: row.try_get("role")?,
        is_active: row.try_get("is_active")?,
        must_change_password: row.try_get("must_change_password")?,
        created_at: created_at.to_rfc3339(),
    })
}

fn db_error(message: &str) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({"code":"DATABASE_ERROR","message":message})),
    )
        .into_response()
}

fn validation_error(message: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({"code":"VALIDATION_ERROR","message":message})),
    )
        .into_response()
}

fn conflict_error(message: &str) -> Response {
    (
        StatusCode::CONFLICT,
        Json(serde_json::json!({"code":"CONFLICT","message":message})),
    )
        .into_response()
}

fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({"code":"NOT_FOUND","message":"user not found"})),
    )
        .into_response()
}

async fn revoke_refresh_tokens(
    conn: &mut sqlx::PgConnection,
    user_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at=now() WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .execute(conn)
    .await
    .map(|_| ())
}

#[utoipa::path(
    get,
    path = "/api/admin/users",
    tag = "admin",
    summary = "Список пользователей",
    responses(
        (status = 200, description = "Пользователи", body = [UserView]),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn list_users(State(state): State<AppState>, _access: AdminAccess) -> Response {
    let rows = sqlx::query(
        "SELECT id,email,full_name,role,is_active,must_change_password,created_at FROM users ORDER BY id",
    )
    .fetch_all(&state.pool)
    .await;
    match rows {
        Ok(rows) => match rows.iter().map(row_to_user).collect::<Result<Vec<_>, _>>() {
            Ok(out) => (StatusCode::OK, Json(out)).into_response(),
            Err(_) => db_error("database error"),
        },
        Err(_) => db_error("database unavailable"),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/users",
    tag = "admin",
    summary = "Создание сотрудника",
    request_body = CreateUserRequest,
    responses(
        (status = 201, description = "Создан, при первом входе сменит пароль", body = UserView),
        (status = 400, description = "Ошибка в данных", body = ErrorResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 409, description = "Email уже занят", body = ErrorResponse),
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    Json(body): Json<CreateUserRequest>,
) -> Response {
    let admin = access.0;
    if !ASSIGNABLE_ROLES.contains(&body.role.as_str()) {
        return validation_error(ROLE_MESSAGE);
    }

    let email = body.email.trim().to_lowercase();
    if email.is_empty() {
        return validation_error("email cannot be empty");
    }

    let full_name = body.full_name.trim().to_string();
    if full_name.is_empty() {
        return validation_error("full_name cannot be empty");
    }

    if body.password.len() < 8 {
        return validation_error("password must be at least 8 characters");
    }

    let hash = match crate::auth::hash_password(&body.password) {
        Ok(v) => v,
        Err(e) => return validation_error(&e),
    };

    let mut tx = match state.pool.begin().await {
        Ok(v) => v,
        Err(_) => return db_error("database unavailable"),
    };

    let result = sqlx::query(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,$3,$4,true,true) \
         RETURNING id,email,full_name,role,is_active,must_change_password,created_at",
    )
    .bind(&email)
    .bind(&hash)
    .bind(&full_name)
    .bind(&body.role)
    .fetch_one(&mut *tx)
    .await;

    let row = match result {
        Ok(row) => row,
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return conflict_error("email already exists");
        }
        Err(_) => return db_error("database error"),
    };

    let user = match row_to_user(&row) {
        Ok(v) => v,
        Err(_) => return db_error("database error"),
    };

    if crate::audit::record(
        &mut tx,
        Some(admin.id),
        "user.create",
        "user",
        Some(&user.id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({"email": user.email, "role": user.role}),
    )
    .await
    .is_err()
    {
        return db_error("database error");
    }

    if tx.commit().await.is_err() {
        return db_error("database error");
    }

    (StatusCode::CREATED, Json(user)).into_response()
}

#[utoipa::path(
    patch,
    path = "/api/admin/users/{id}",
    tag = "admin",
    summary = "Изменение пользователя",
    params(("id" = i64, Path, description = "Пользователь")),
    request_body = UpdateUserRequest,
    responses(
        (status = 200, description = "Пользователь изменён", body = UserView),
        (status = 400, description = "Ошибка в данных", body = ErrorResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 409, description = "Email занят, правка себя или роли supplier", body = ErrorResponse),
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    Path(id): Path<i64>,
    Json(body): Json<UpdateUserRequest>,
) -> Response {
    let admin = access.0;

    let email = body.email.map(|v| v.trim().to_lowercase());
    let full_name = body.full_name.map(|v| v.trim().to_string());
    let role = body.role;
    let is_active = body.is_active;

    if email.is_none() && full_name.is_none() && role.is_none() && is_active.is_none() {
        return validation_error("no fields to update");
    }
    if email.as_deref() == Some("") {
        return validation_error("email cannot be empty");
    }
    if full_name.as_deref() == Some("") {
        return validation_error("full_name cannot be empty");
    }
    if let Some(role) = role.as_deref()
        && !ASSIGNABLE_ROLES.contains(&role)
    {
        return validation_error(ROLE_MESSAGE);
    }
    if admin.id == id {
        if is_active == Some(false) {
            return conflict_error("cannot disable yourself");
        }
        if role.as_deref().is_some_and(|role| role != admin.role) {
            return conflict_error("cannot change your own role");
        }
    }

    let mut tx = match state.pool.begin().await {
        Ok(v) => v,
        Err(_) => return db_error("database unavailable"),
    };

    let current = sqlx::query(
        "SELECT id,email,full_name,role,is_active,must_change_password,created_at \
         FROM users WHERE id=$1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await;
    let current = match current {
        Ok(Some(row)) => match row_to_user(&row) {
            Ok(v) => v,
            Err(_) => return db_error("database error"),
        },
        Ok(None) => {
            return not_found();
        }
        Err(_) => return db_error("database error"),
    };

    if current.role == "supplier" && role.is_some() {
        return conflict_error("supplier role cannot be changed");
    }

    let result = sqlx::query(
        "UPDATE users SET email=COALESCE($1,email), full_name=COALESCE($2,full_name), \
         role=COALESCE($3,role), is_active=COALESCE($4,is_active) WHERE id=$5 \
         RETURNING id,email,full_name,role,is_active,must_change_password,created_at",
    )
    .bind(&email)
    .bind(&full_name)
    .bind(&role)
    .bind(is_active)
    .bind(id)
    .fetch_one(&mut *tx)
    .await;
    let user = match result {
        Ok(row) => match row_to_user(&row) {
            Ok(v) => v,
            Err(_) => return db_error("database error"),
        },
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return conflict_error("email already exists");
        }
        Err(_) => return db_error("database error"),
    };

    if !user.is_active && revoke_refresh_tokens(&mut tx, id).await.is_err() {
        return db_error("database error");
    }

    if crate::audit::record(
        &mut tx,
        Some(admin.id),
        "user.update",
        "user",
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "email": {"from": current.email, "to": user.email},
            "full_name": {"from": current.full_name, "to": user.full_name},
            "role": {"from": current.role, "to": user.role},
            "is_active": {"from": current.is_active, "to": user.is_active},
        }),
    )
    .await
    .is_err()
    {
        return db_error("database error");
    }

    if tx.commit().await.is_err() {
        return db_error("database error");
    }

    (StatusCode::OK, Json(user)).into_response()
}

#[utoipa::path(
    post,
    path = "/api/admin/users/{id}/reset-password",
    tag = "admin",
    summary = "Сброс пароля",
    params(("id" = i64, Path, description = "Пользователь")),
    responses(
        (status = 200, description = "Временный пароль", body = TemporaryPasswordResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 409, description = "Свой пароль так сбросить нельзя", body = ErrorResponse),
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn reset_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    Path(id): Path<i64>,
) -> Response {
    let admin = access.0;
    if admin.id == id {
        return conflict_error("use password change for your own account");
    }

    let temporary_password = Uuid::new_v4().simple().to_string();
    let hash = match crate::auth::hash_password(&temporary_password) {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"INTERNAL_ERROR","message":"password hashing failed"})),
            )
                .into_response();
        }
    };

    let mut tx = match state.pool.begin().await {
        Ok(v) => v,
        Err(_) => return db_error("database unavailable"),
    };

    let updated =
        sqlx::query("UPDATE users SET password_hash=$1, must_change_password=true WHERE id=$2")
            .bind(&hash)
            .bind(id)
            .execute(&mut *tx)
            .await;
    match updated {
        Ok(result) if result.rows_affected() == 0 => return not_found(),
        Ok(_) => {}
        Err(_) => return db_error("database error"),
    }

    if revoke_refresh_tokens(&mut tx, id).await.is_err() {
        return db_error("database error");
    }

    if crate::audit::record(
        &mut tx,
        Some(admin.id),
        "auth.password_reset",
        "user",
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({}),
    )
    .await
    .is_err()
    {
        return db_error("database error");
    }

    if tx.commit().await.is_err() {
        return db_error("database error");
    }

    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(TemporaryPasswordResponse { temporary_password }),
    )
        .into_response()
}
