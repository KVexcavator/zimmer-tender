use crate::AppState;
use crate::audit::{AuditAction, AuditObject};
use crate::auth::AdminAccess;
use crate::error::{ApiError, ErrorCode, ErrorResponse, FieldCode, FieldErrors};
use crate::extract::{ApiJson, ApiPath};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

// `supplier` появляется только через регистрацию вместе с профилем поставщика.
const ASSIGNABLE_ROLES: [&str; 4] = ["admin", "manager", "expert", "approver"];

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct UserView {
    id: i64,
    email: String,
    full_name: String,
    role: String,
    is_active: bool,
    must_change_password: bool,
    #[schema(value_type = String, format = DateTime)]
    #[serde(serialize_with = "rfc3339")]
    created_at: chrono::DateTime<chrono::Utc>,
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

pub(crate) fn rfc3339<S: serde::Serializer>(
    at: &chrono::DateTime<chrono::Utc>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&at.to_rfc3339())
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
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn list_users(
    State(state): State<AppState>,
    _access: AdminAccess,
) -> Result<Json<Vec<UserView>>, ApiError> {
    let users = sqlx::query_as(
        "SELECT id,email,full_name,role,is_active,must_change_password,created_at \
         FROM users ORDER BY id",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(users))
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
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    ApiJson(body): ApiJson<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserView>), ApiError> {
    let admin = access.0;
    let mut errors = FieldErrors::default();
    errors.email(&body.email);
    errors.filled("full_name", &body.full_name);
    errors.password(&body.password);
    let assignable = ASSIGNABLE_ROLES.contains(&body.role.as_str());
    errors.require(assignable, "role", FieldCode::NotAllowed);
    errors.finish()?;
    let hash = crate::auth::hash_password(&body.password).map_err(ApiError::internal)?;

    let mut tx = state.pool.begin().await?;
    let user: UserView = sqlx::query_as(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,$3,$4,true,true) \
         RETURNING id,email,full_name,role,is_active,must_change_password,created_at",
    )
    .bind(body.email.trim().to_lowercase())
    .bind(&hash)
    .bind(body.full_name.trim())
    .bind(&body.role)
    .fetch_one(&mut *tx)
    .await?;
    crate::audit::record(
        &mut tx,
        Some(admin.id),
        AuditAction::UserCreate,
        AuditObject::User,
        Some(&user.id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({"email": user.email, "role": user.role}),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(user)))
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
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<UpdateUserRequest>,
) -> Result<Json<UserView>, ApiError> {
    let admin = access.0;
    let email = body.email.map(|v| v.trim().to_lowercase());
    let full_name = body.full_name.map(|v| v.trim().to_string());
    let role = body.role;
    let is_active = body.is_active;

    if email.is_none() && full_name.is_none() && role.is_none() && is_active.is_none() {
        return Err(ErrorCode::NoChanges.into());
    }
    let mut errors = FieldErrors::default();
    if let Some(email) = &email {
        errors.email(email);
    }
    if let Some(full_name) = &full_name {
        errors.filled("full_name", full_name);
    }
    if let Some(role) = role.as_deref() {
        let assignable = ASSIGNABLE_ROLES.contains(&role);
        errors.require(assignable, "role", FieldCode::NotAllowed);
    }
    errors.finish()?;
    if admin.id == id {
        if is_active == Some(false) {
            return Err(ErrorCode::CannotDisableSelf.into());
        }
        if role.as_deref().is_some_and(|role| role != admin.role) {
            return Err(ErrorCode::CannotChangeOwnRole.into());
        }
    }

    let mut tx = state.pool.begin().await?;
    let current: UserView = sqlx::query_as(
        "SELECT id,email,full_name,role,is_active,must_change_password,created_at \
         FROM users WHERE id=$1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ErrorCode::UserNotFound)?;
    if current.role == "supplier" && role.is_some() {
        return Err(ErrorCode::SupplierRoleFixed.into());
    }

    let user: UserView = sqlx::query_as(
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
    .await?;
    if !user.is_active {
        revoke_refresh_tokens(&mut tx, id).await?;
    }
    crate::audit::record(
        &mut tx,
        Some(admin.id),
        AuditAction::UserUpdate,
        AuditObject::User,
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "email": {"from": current.email, "to": user.email},
            "full_name": {"from": current.full_name, "to": user.full_name},
            "role": {"from": current.role, "to": user.role},
            "is_active": {"from": current.is_active, "to": user.is_active},
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(user))
}

#[utoipa::path(
    post,
    path = "/api/admin/users/{id}/reset-password",
    tag = "admin",
    summary = "Сброс пароля",
    params(("id" = i64, Path, description = "Пользователь")),
    responses(
        (status = 400, description = "Неверный номер в адресе", body = ErrorResponse),
        (status = 200, description = "Временный пароль", body = TemporaryPasswordResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 403, description = "Роль не разрешена или нужно сменить пароль", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 409, description = "Свой пароль так сбросить нельзя", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn reset_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    ApiPath(id): ApiPath<i64>,
) -> Result<impl IntoResponse, ApiError> {
    let admin = access.0;
    if admin.id == id {
        return Err(ErrorCode::CannotResetOwnPassword.into());
    }
    let temporary_password = Uuid::new_v4().simple().to_string();
    let hash = crate::auth::hash_password(&temporary_password).map_err(ApiError::internal)?;

    let mut tx = state.pool.begin().await?;
    let updated =
        sqlx::query("UPDATE users SET password_hash=$1, must_change_password=true WHERE id=$2")
            .bind(&hash)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    if updated.rows_affected() == 0 {
        return Err(ErrorCode::UserNotFound.into());
    }
    revoke_refresh_tokens(&mut tx, id).await?;
    crate::audit::record(
        &mut tx,
        Some(admin.id),
        AuditAction::PasswordReset,
        AuditObject::User,
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({}),
    )
    .await?;
    tx.commit().await?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(TemporaryPasswordResponse { temporary_password }),
    ))
}
