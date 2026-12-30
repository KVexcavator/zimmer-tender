use std::sync::Arc;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::SET_COOKIE, request::Parts},
    response::{IntoResponse, Response},
};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::audit::{AuditAction, AuditObject};
use crate::error::{ApiError, ErrorCode, ErrorResponse, FieldCode, FieldErrors};
use crate::error_log::RequestContext;
use crate::extract::ApiJson;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: i64,
    pub role: String,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Clone, Debug)]
pub struct AuthenticatedUser {
    pub id: i64,
    pub email: String,
    pub full_name: String,
    pub role: String,
    pub must_change_password: bool,
}

#[derive(Clone, Debug)]
pub struct SupplierAccess(pub AuthenticatedUser);

#[derive(Clone, Debug)]
pub struct ManagerAccess(pub AuthenticatedUser);

#[derive(Clone, Debug)]
pub struct ManagerOrAdminAccess(pub AuthenticatedUser);

#[derive(Clone, Debug)]
pub struct AdminAccess(pub AuthenticatedUser);

#[derive(Deserialize, ToSchema)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub full_name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct PasswordRequest {
    pub current_password: String,
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct RegisterResponse {
    pub id: i64,
    /// Всегда `incomplete`: компанию и БИН поставщик указывает в профиле.
    pub status: String,
}

#[derive(Serialize, ToSchema)]
pub struct LoginResponse {
    pub access_token: String,
    pub must_change_password: bool,
    pub role: String,
}

#[derive(Serialize, ToSchema)]
pub struct RefreshResponse {
    pub access_token: String,
    pub role: String,
}

#[derive(Serialize, ToSchema)]
pub struct MeResponse {
    pub id: i64,
    pub email: String,
    pub full_name: String,
    pub role: String,
    pub must_change_password: bool,
}

#[derive(Serialize, ToSchema)]
pub struct OkResponse {
    pub ok: bool,
}

fn access_token(state: &AppState, user_id: i64, role: &str) -> Result<String, ApiError> {
    let now = jsonwebtoken::get_current_timestamp() as usize;
    let key = EncodingKey::from_secret(state.jwt_secret.as_bytes())?;
    let claims = Claims {
        sub: user_id,
        role: role.to_string(),
        exp: now + 15 * 60,
        iat: now,
    };
    Ok(encode(&Header::default(), &claims, &key)?)
}

pub(crate) fn ip(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// Событие входа или сессии.
async fn audit(
    conn: &mut sqlx::PgConnection,
    actor: Option<i64>,
    action: AuditAction,
    headers: &HeaderMap,
    details: serde_json::Value,
) -> Result<(), sqlx::Error> {
    crate::audit::record(
        conn,
        actor,
        action,
        AuditObject::Auth,
        None,
        ip(headers).as_deref(),
        details,
    )
    .await
}

#[utoipa::path(
    post,
    path = "/api/auth/register",
    tag = "auth",
    summary = "Регистрация поставщика",
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "Создан профиль incomplete", body = RegisterResponse),
        (status = 400, description = "Ошибка в данных", body = ErrorResponse),
        (status = 409, description = "Email уже занят", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    ),
    security(())
)]
pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<RegisterRequest>,
) -> Result<(StatusCode, Json<RegisterResponse>), ApiError> {
    let mut errors = FieldErrors::default();
    errors.email(&body.email);
    errors.filled("full_name", &body.full_name);
    errors.password(&body.password);
    errors.finish()?;
    let hash = hash_password(&body.password).map_err(ApiError::internal)?;

    let mut tx = state.pool.begin().await?;
    let user_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,$3,'supplier',true,false) RETURNING id",
    )
    .bind(body.email.trim().to_lowercase())
    .bind(hash)
    .bind(body.full_name.trim())
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO suppliers (user_id,status) VALUES ($1,'incomplete')")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let details = serde_json::json!({"supplier":"incomplete"});
    audit(
        &mut tx,
        Some(user_id),
        AuditAction::Register,
        &headers,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(RegisterResponse {
            id: user_id,
            status: "incomplete".to_string(),
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/api/auth/login",
    tag = "auth",
    summary = "Вход",
    request_body = Credentials,
    responses(
        (status = 200, description = "Вход выполнен", body = LoginResponse, headers(("set-cookie" = String, description = "HttpOnly refresh-cookie"))),
        (status = 401, description = "Неверный email или пароль", body = ErrorResponse),
        (status = 429, description = "Слишком много неудачных попыток", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    ),
    security(())
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<Credentials>,
) -> Result<Response, ApiError> {
    let email = body.email.trim().to_lowercase();
    let client_ip = ip(&headers).unwrap_or_else(|| "unknown".to_string());
    check_attempt_limit(&state, &email, &client_ip).await?;

    let user: Option<(i64, String, String, bool, bool)> = sqlx::query_as(
        "SELECT id,password_hash,role,is_active,must_change_password \
         FROM users WHERE lower(email)=lower($1)",
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await?;
    let user_id = user.as_ref().map(|user| user.0);
    let valid = match user {
        Some(user) if user.3 && verify_password(&body.password, &user.1)? => Some(user),
        _ => None,
    };
    let Some((id, _, role, _, must_change_password)) = valid else {
        record_failed_login(&state, user_id, &email, &client_ip, &headers).await?;
        return Err(ErrorCode::InvalidCredentials.into());
    };

    let access_token = access_token(&state, id, &role)?;
    let refresh = new_refresh_token();
    let mut tx = state.pool.begin().await?;
    insert_refresh_token(&mut tx, id, Uuid::new_v4(), &refresh).await?;
    let details = serde_json::json!({"role":role});
    audit(&mut tx, Some(id), AuditAction::Login, &headers, details).await?;
    tx.commit().await?;

    let body = LoginResponse {
        access_token,
        must_change_password,
        role,
    };
    with_refresh_cookie(Json(body), &state, &refresh)
}

#[utoipa::path(
    get,
    path = "/api/auth/me",
    tag = "auth",
    summary = "Текущий пользователь",
    responses(
        (status = 200, description = "Пользователь", body = MeResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn me(user: AuthenticatedUser) -> Json<MeResponse> {
    Json(MeResponse {
        id: user.id,
        email: user.email,
        full_name: user.full_name,
        role: user.role,
        must_change_password: user.must_change_password,
    })
}

#[utoipa::path(
    post,
    path = "/api/auth/password",
    tag = "auth",
    summary = "Смена своего пароля",
    request_body = PasswordRequest,
    responses(
        (status = 200, description = "Пароль изменён, остальные сессии отозваны", body = OkResponse),
        (status = 400, description = "Ошибка в данных", body = ErrorResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 429, description = "Слишком много неудачных попыток", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn password(
    State(state): State<AppState>,
    headers: HeaderMap,
    user: AuthenticatedUser,
    ApiJson(body): ApiJson<PasswordRequest>,
) -> Result<Json<OkResponse>, ApiError> {
    // Подбор текущего пароля ограничен тем же счётчиком, что и вход.
    let email = user.email.to_lowercase();
    let client_ip = ip(&headers).unwrap_or_else(|| "unknown".to_string());
    check_attempt_limit(&state, &email, &client_ip).await?;

    let mut tx = state.pool.begin().await?;
    let current_hash: String =
        sqlx::query_scalar("SELECT password_hash FROM users WHERE id=$1 FOR UPDATE")
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await?;
    if !verify_password(&body.current_password, &current_hash)? {
        insert_login_attempt(&mut tx, &email, &client_ip).await?;
        tx.commit().await?;
        return Err(ApiError::from(ErrorCode::InvalidCurrentPassword)
            .on_field("current_password", FieldCode::Wrong));
    }
    let mut errors = FieldErrors::default();
    let changed = body.password != body.current_password;
    errors.require(changed, "password", FieldCode::SameAsCurrent);
    errors.password(&body.password);
    errors.finish()?;
    let hash = hash_password(&body.password).map_err(ApiError::internal)?;

    sqlx::query("UPDATE users SET password_hash=$1,must_change_password=false WHERE id=$2")
        .bind(hash)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;

    // Остаётся только сессия, из которой меняют пароль. Без её cookie отзываются все.
    let own_session = refresh_token_from_cookie(&headers).map(refresh_hash);
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at=now() \
         WHERE user_id=$1 AND revoked_at IS NULL AND family_id IS DISTINCT FROM ( \
             SELECT family_id FROM refresh_tokens \
             WHERE token_hash=$2 AND user_id=$1 AND used_at IS NULL AND revoked_at IS NULL)",
    )
    .bind(user.id)
    .bind(own_session)
    .execute(&mut *tx)
    .await?;

    let details = serde_json::json!({});
    audit(
        &mut tx,
        Some(user.id),
        AuditAction::PasswordChange,
        &headers,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(OkResponse { ok: true }))
}

fn refresh_token_from_cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("cookie")?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|part| part.trim().strip_prefix("refresh_token="))
}

#[utoipa::path(
    post,
    path = "/api/auth/refresh",
    tag = "auth",
    summary = "Обмен refresh-токена",
    responses(
        (status = 200, description = "Новая пара токенов", body = RefreshResponse, headers(("set-cookie" = String, description = "HttpOnly refresh-cookie"))),
        (status = 401, description = "Токен недействителен", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    ),
    security(("refresh_cookie" = []))
)]
pub async fn refresh(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let token = refresh_token_from_cookie(&headers).ok_or(ErrorCode::Unauthorized)?;
    let hash = refresh_hash(token);
    let client_ip = ip(&headers);
    let mut tx = state.pool.begin().await?;

    let exchanged: Option<(i64, Uuid)> = sqlx::query_as(
        "UPDATE refresh_tokens SET used_at=now() \
         WHERE token_hash=$1 AND used_at IS NULL AND revoked_at IS NULL AND expires_at > now() \
         RETURNING user_id,family_id",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((user_id, family)) = exchanged else {
        // Повтор: токен уже обменяли. Просроченный или отозванный токен кражей не считается.
        let reused: Option<(i64, Uuid)> = sqlx::query_as(
            "SELECT user_id,family_id FROM refresh_tokens \
             WHERE token_hash=$1 AND used_at IS NOT NULL",
        )
        .bind(&hash)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((user_id, family)) = reused {
            revoke_family(&mut tx, family).await?;
            crate::audit::record(
                &mut tx,
                Some(user_id),
                AuditAction::RefreshReuse,
                AuditObject::RefreshToken,
                None,
                client_ip.as_deref(),
                serde_json::json!({}),
            )
            .await?;
            // Отзыв сохраняется, хотя ответ 401.
            tx.commit().await?;
        }
        return Err(ErrorCode::Unauthorized.into());
    };

    let (role, is_active): (String, bool) =
        sqlx::query_as("SELECT role,is_active FROM users WHERE id=$1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
    if !is_active {
        revoke_family(&mut tx, family).await?;
        tx.commit().await?;
        return Err(ErrorCode::AccountDisabled.into());
    }

    let new_refresh = new_refresh_token();
    insert_refresh_token(&mut tx, user_id, family, &new_refresh).await?;
    let access_token = access_token(&state, user_id, &role)?;
    crate::audit::record(
        &mut tx,
        Some(user_id),
        AuditAction::Refresh,
        AuditObject::RefreshToken,
        None,
        client_ip.as_deref(),
        serde_json::json!({}),
    )
    .await?;
    tx.commit().await?;

    let body = RefreshResponse { access_token, role };
    with_refresh_cookie(Json(body), &state, &new_refresh)
}

#[utoipa::path(
    post,
    path = "/api/auth/logout",
    tag = "auth",
    summary = "Выход из всех сессий",
    responses(
        (status = 200, description = "Сессии отозваны", body = OkResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    user: AuthenticatedUser,
) -> Result<Response, ApiError> {
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at=now() WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    let details = serde_json::json!({});
    audit(
        &mut tx,
        Some(user.id),
        AuditAction::Logout,
        &headers,
        details,
    )
    .await?;
    tx.commit().await?;

    let mut response = Json(OkResponse { ok: true }).into_response();
    response.headers_mut().append(
        SET_COOKIE,
        HeaderValue::from_static(
            "refresh_token=; HttpOnly; SameSite=Strict; Path=/api/auth; Max-Age=0",
        ),
    );
    Ok(response)
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(ErrorCode::Unauthorized)?;
        let key = DecodingKey::from_secret(state.jwt_secret.as_bytes())?;
        // Чем именно плох токен, клиенту знать не нужно.
        let Ok(decoded) = decode::<Claims>(token, &key, &Validation::default()) else {
            return Err(ErrorCode::Unauthorized.into());
        };

        // Токен проверен, поэтому автор запроса известен, даже если база не ответит.
        if let Some(request) = parts.extensions.get::<Arc<RequestContext>>() {
            request.set_user(decoded.claims.sub);
        }

        let row: Option<(i64, String, String, String, bool, bool)> = sqlx::query_as(
            "SELECT id,email,full_name,role,must_change_password,is_active \
             FROM users WHERE id=$1",
        )
        .bind(decoded.claims.sub)
        .fetch_optional(&state.pool)
        .await?;
        let (id, email, full_name, role, must_change_password, is_active) =
            row.ok_or(ErrorCode::Unauthorized)?;
        if !is_active {
            return Err(ErrorCode::AccountDisabled.into());
        }

        let allowed_with_temporary_password = matches!(
            parts.uri.path(),
            "/api/auth/me" | "/api/auth/password" | "/api/auth/logout"
        );
        if must_change_password && !allowed_with_temporary_password {
            return Err(ErrorCode::PasswordChangeRequired.into());
        }

        Ok(Self {
            id,
            email,
            full_name,
            role,
            must_change_password,
        })
    }
}

async fn access_denied(state: &AppState, parts: &Parts, user: &AuthenticatedUser) -> ApiError {
    // Данные не меняются, поэтому при сбое журнала отказ остаётся отказом, а ошибка идёт в журнал сбоев.
    let recorded = async {
        let mut conn = state.pool.acquire().await?;
        crate::audit::record(
            &mut conn,
            Some(user.id),
            AuditAction::AccessDenied,
            AuditObject::Http,
            Some(parts.uri.path()),
            ip(&parts.headers).as_deref(),
            serde_json::json!({"method": parts.method.as_str(), "actual_role": user.role}),
        )
        .await
    }
    .await;
    if let Err(error) = recorded {
        let error = ApiError::from(error);
        if let Some(request) = parts.extensions.get::<Arc<RequestContext>>() {
            let cause = format!("access.denied не записан в audit_log: {}", error.cause());
            state.errors.request_failed(request, error.code(), &cause);
        }
    }
    ErrorCode::Forbidden.into()
}

impl FromRequestParts<AppState> for SupplierAccess {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthenticatedUser::from_request_parts(parts, state).await?;
        if user.role != "supplier" {
            return Err(access_denied(state, parts, &user).await);
        }
        Ok(Self(user))
    }
}

impl FromRequestParts<AppState> for ManagerAccess {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthenticatedUser::from_request_parts(parts, state).await?;
        if user.role != "manager" {
            return Err(access_denied(state, parts, &user).await);
        }
        Ok(Self(user))
    }
}

impl FromRequestParts<AppState> for ManagerOrAdminAccess {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthenticatedUser::from_request_parts(parts, state).await?;
        if !matches!(user.role.as_str(), "manager" | "admin") {
            return Err(access_denied(state, parts, &user).await);
        }
        Ok(Self(user))
    }
}

impl FromRequestParts<AppState> for AdminAccess {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthenticatedUser::from_request_parts(parts, state).await?;
        if user.role != "admin" {
            return Err(access_denied(state, parts, &user).await);
        }
        Ok(Self(user))
    }
}

pub(crate) const PASSWORD_MIN_CHARS: usize = 8;

/// Длину пароля проверяет `FieldErrors::password`.
pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut rand_core::OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| error.to_string())
}

/// Неверный пароль это `false`, а испорченный хеш в базе это поломка.
fn verify_password(password: &str, hash: &str) -> Result<bool, ApiError> {
    use argon2::password_hash::Error;
    let checked = PasswordHash::new(hash)
        .and_then(|hash| Argon2::default().verify_password(password.as_bytes(), &hash));
    match checked {
        Ok(()) => Ok(true),
        Err(Error::Password) => Ok(false),
        Err(error) => Err(ApiError::internal(error.to_string())),
    }
}

fn refresh_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Два случайных UUID: 244 бита случайности.
fn new_refresh_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

async fn insert_refresh_token(
    conn: &mut sqlx::PgConnection,
    user_id: i64,
    family: Uuid,
    token: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id,family_id,token_hash,expires_at) VALUES ($1,$2,$3,$4)",
    )
    .bind(user_id)
    .bind(family)
    .bind(refresh_hash(token))
    .bind(chrono::Utc::now() + chrono::Duration::days(7))
    .execute(conn)
    .await
    .map(|_| ())
}

async fn revoke_family(conn: &mut sqlx::PgConnection, family: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at=now() WHERE family_id=$1 AND revoked_at IS NULL",
    )
    .bind(family)
    .execute(conn)
    .await
    .map(|_| ())
}

fn with_refresh_cookie(
    body: impl IntoResponse,
    state: &AppState,
    token: &str,
) -> Result<Response, ApiError> {
    let cookie =
        HeaderValue::from_str(&refresh_cookie(state, token)).map_err(ApiError::internal)?;
    let mut response = body.into_response();
    response.headers_mut().append(SET_COOKIE, cookie);
    Ok(response)
}

fn refresh_cookie(state: &AppState, token: &str) -> String {
    let secure = if state.cookie_secure { "; Secure" } else { "" };
    format!(
        "refresh_token={token}; HttpOnly; SameSite=Strict; Path=/api/auth; Max-Age={};{}",
        7 * 24 * 60 * 60,
        secure.trim_start()
    )
}

/// Если счётчик прочитать не удалось, вход закрыт: лимит нельзя обойти поломкой.
async fn check_attempt_limit(state: &AppState, email: &str, ip: &str) -> Result<(), ApiError> {
    if recent_failed_login_count(state, email, ip).await? >= 5 {
        return Err(ErrorCode::TooManyAttempts.into());
    }
    Ok(())
}

async fn recent_failed_login_count(
    state: &AppState,
    email: &str,
    ip: &str,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM login_attempts WHERE email=$1 AND ip=$2 AND attempted_at >= now()-interval '15 minutes'",
    )
    .bind(email)
    .bind(ip)
    .fetch_one(&state.pool)
    .await
}

async fn insert_login_attempt(
    conn: &mut sqlx::PgConnection,
    email: &str,
    ip: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO login_attempts (email, ip) VALUES ($1,$2)")
        .bind(email)
        .bind(ip)
        .execute(conn)
        .await
        .map(|_| ())
}

async fn record_failed_login(
    state: &AppState,
    user_id: Option<i64>,
    email: &str,
    client_ip: &str,
    headers: &HeaderMap,
) -> Result<(), sqlx::Error> {
    let mut tx = state.pool.begin().await?;
    insert_login_attempt(&mut tx, email, client_ip).await?;
    audit(
        &mut tx,
        user_id,
        AuditAction::LoginFailed,
        headers,
        serde_json::json!({}),
    )
    .await?;
    tx.commit().await
}
