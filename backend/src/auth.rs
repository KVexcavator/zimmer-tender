use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, StatusCode, header::SET_COOKIE, request::Parts},
    response::{IntoResponse, Response},
};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::AppState;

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

#[derive(Deserialize)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub full_name: String,
    pub company_name: String,
    pub bin: String,
}

#[derive(Deserialize)]
pub struct PasswordRequest {
    pub current_password: String,
    pub password: String,
}

fn now_secs() -> usize {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize
}

fn access_token(
    state: &AppState,
    user_id: i64,
    role: &str,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = now_secs();
    let key = EncodingKey::from_secret(state.jwt_secret.as_bytes()).map_err(|_| {
        jsonwebtoken::errors::Error::from(jsonwebtoken::errors::ErrorKind::InvalidKeyFormat)
    })?;
    encode(
        &Header::default(),
        &Claims {
            sub: user_id,
            role: role.to_string(),
            exp: now + 15 * 60,
            iat: now,
        },
        &key,
    )
}

pub(crate) fn ip(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

async fn audit(
    state: &AppState,
    actor: Option<i64>,
    action: &str,
    ip: Option<&str>,
    details: serde_json::Value,
) {
    if let Ok(mut conn) = state.pool.acquire().await {
        let _ = crate::audit::record(&mut conn, actor, action, "auth", None, ip, details).await;
    }
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RegisterRequest>,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    if body.password.len() < 8 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({"code":"VALIDATION_ERROR","message":"password must be at least 8 characters"}),
            ),
        ));
    }
    if body.bin.len() != 12 || !body.bin.chars().all(|c| c.is_ascii_digit()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({"code":"VALIDATION_ERROR","message":"BIN must contain 12 digits"}),
            ),
        ));
    }
    let hash = hash_password(&body.password).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"code":"VALIDATION_ERROR","message":e})),
        )
    })?;

    let mut tx = state.pool.begin().await.map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
        )
    })?;
    let result = sqlx::query("INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) VALUES ($1,$2,$3,'supplier',true,false) RETURNING id")
        .bind(body.email.trim().to_lowercase()).bind(hash).bind(body.full_name.trim()).fetch_one(&mut *tx).await;
    let user_id = match result {
        Ok(row) => row.try_get::<i64, _>("id").map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
            )
        })?,
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err((
                StatusCode::CONFLICT,
                Json(
                    serde_json::json!({"code":"CONFLICT","message":"email or BIN already exists"}),
                ),
            ));
        }
        Err(_) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
            ));
        }
    };
    sqlx::query("INSERT INTO suppliers (user_id,name,bin,status) VALUES ($1,$2,$3,'pending')")
        .bind(user_id)
        .bind(body.company_name.trim())
        .bind(body.bin.trim())
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            (
                StatusCode::CONFLICT,
                Json(
                    serde_json::json!({"code":"CONFLICT","message":"email or BIN already exists"}),
                ),
            )
        })?;
    tx.commit().await.map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
        )
    })?;
    audit(
        &state,
        Some(user_id),
        "supplier.register",
        ip(&headers).as_deref(),
        serde_json::json!({"supplier":"pending"}),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({"id":user_id,"status":"pending"})),
    )
        .into_response())
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Credentials>,
) -> Response {
    let email = body.email.trim().to_lowercase();
    let client_ip = ip(&headers).unwrap_or_else(|| "unknown".to_string());

    if matches!(
        recent_failed_login_count(&state, &email, &client_ip).await,
        Ok(count) if count >= 5
    ) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({"code":"TOO_MANY_ATTEMPTS","message":"слишком много неудачных попыток входа"})),
        )
            .into_response();
    }

    let wrong = (
        StatusCode::UNAUTHORIZED,
        Json(
            serde_json::json!({"code":"INVALID_CREDENTIALS","message":"Неверный email или пароль"}),
        ),
    )
        .into_response();
    let row = sqlx::query("SELECT id,password_hash,role,is_active,must_change_password FROM users WHERE lower(email)=lower($1)")
        .bind(body.email.trim()).fetch_optional(&state.pool).await;
    let row = match row {
        Ok(Some(row)) => row,
        Ok(None) => {
            record_failed_login(&state, &email, &client_ip).await;
            audit(
                &state,
                None,
                "login.failed",
                ip(&headers).as_deref(),
                serde_json::json!({}),
            )
            .await;
            return wrong;
        }
        Err(_) => return wrong,
    };
    let id: i64 = row.try_get("id").unwrap_or(0);
    let hash: String = row.try_get("password_hash").unwrap_or_default();
    let role: String = row.try_get("role").unwrap_or_default();
    let active: bool = row.try_get("is_active").unwrap_or(false);
    if !active || !verify_password(&body.password, &hash) {
        record_failed_login(&state, &email, &client_ip).await;
        audit(
            &state,
            Some(id),
            "login.failed",
            ip(&headers).as_deref(),
            serde_json::json!({}),
        )
        .await;
        return wrong;
    }

    let access =
        match access_token(&state, id, &role) {
            Ok(v) => v,
            Err(_) => return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(
                    serde_json::json!({"code":"CONFIG_ERROR","message":"JWT configuration error"}),
                ),
            )
                .into_response(),
        };
    let refresh = Uuid::new_v4().simple().to_string() + &Uuid::new_v4().simple().to_string();
    let family = Uuid::new_v4();
    let hash = refresh_hash(&refresh);
    let expires = chrono::Utc::now() + chrono::Duration::days(7);
    let _ = sqlx::query(
        "INSERT INTO refresh_tokens (user_id,family_id,token_hash,expires_at) VALUES ($1,$2,$3,$4)",
    )
    .bind(id)
    .bind(family)
    .bind(hash)
    .bind(expires)
    .execute(&state.pool)
    .await;
    audit(
        &state,
        Some(id),
        "login.success",
        ip(&headers).as_deref(),
        serde_json::json!({"role":role}),
    )
    .await;
    let must_change: bool = row.try_get("must_change_password").unwrap_or(false);
    let mut response = (StatusCode::OK, Json(serde_json::json!({"access_token":access,"must_change_password":must_change,"role":role}))).into_response();
    response.headers_mut().append(
        SET_COOKIE,
        refresh_cookie(&state, &refresh).parse().unwrap(),
    );
    response
}

pub async fn me(State(_state): State<AppState>, user: AuthenticatedUser) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "id": user.id,
            "email": user.email,
            "full_name": user.full_name,
            "role": user.role,
            "must_change_password": user.must_change_password
        })),
    )
        .into_response()
}

pub async fn password(
    State(state): State<AppState>,
    headers: HeaderMap,
    user: AuthenticatedUser,
    Json(body): Json<PasswordRequest>,
) -> Response {
    let db_error = || {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
        )
            .into_response()
    };
    let bad_request = |code: &str, message: &str| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"code":code,"message":message})),
        )
            .into_response()
    };

    // Подбор текущего пароля ограничен тем же счётчиком, что и вход.
    let email = user.email.to_lowercase();
    let client_ip = ip(&headers).unwrap_or_else(|| "unknown".to_string());
    match recent_failed_login_count(&state, &email, &client_ip).await {
        Ok(count) if count >= 5 => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({"code":"TOO_MANY_ATTEMPTS","message":"слишком много неудачных попыток"})),
            )
                .into_response();
        }
        Ok(_) => {}
        Err(_) => return db_error(),
    }

    let Ok(mut tx) = state.pool.begin().await else {
        return db_error();
    };
    let current_hash: String =
        match sqlx::query_scalar("SELECT password_hash FROM users WHERE id=$1 FOR UPDATE")
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await
        {
            Ok(v) => v,
            Err(_) => return db_error(),
        };
    if !verify_password(&body.current_password, &current_hash) {
        let _ = tx.rollback().await;
        record_failed_login(&state, &email, &client_ip).await;
        return bad_request("INVALID_CURRENT_PASSWORD", "неверный текущий пароль");
    }
    if body.password == body.current_password {
        return bad_request(
            "VALIDATION_ERROR",
            "новый пароль должен отличаться от текущего",
        );
    }
    let hash = match hash_password(&body.password) {
        Ok(v) => v,
        Err(e) => return bad_request("VALIDATION_ERROR", &e),
    };

    if sqlx::query("UPDATE users SET password_hash=$1,must_change_password=false WHERE id=$2")
        .bind(hash)
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .is_err()
    {
        return db_error();
    }

    // Остаётся только сессия, из которой меняют пароль. Без её cookie отзываются все.
    let own_session = refresh_token_from_cookie(&headers).map(refresh_hash);
    if sqlx::query(
        "UPDATE refresh_tokens SET revoked_at=now() \
         WHERE user_id=$1 AND revoked_at IS NULL AND family_id IS DISTINCT FROM ( \
             SELECT family_id FROM refresh_tokens \
             WHERE token_hash=$2 AND user_id=$1 AND used_at IS NULL AND revoked_at IS NULL)",
    )
    .bind(user.id)
    .bind(own_session)
    .execute(&mut *tx)
    .await
    .is_err()
    {
        return db_error();
    }

    if crate::audit::record(
        &mut tx,
        Some(user.id),
        "password.changed",
        "auth",
        None,
        ip(&headers).as_deref(),
        serde_json::json!({}),
    )
    .await
    .is_err()
        || tx.commit().await.is_err()
    {
        return db_error();
    }
    (StatusCode::OK, Json(serde_json::json!({"ok":true}))).into_response()
}

fn refresh_token_from_cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("cookie")?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|part| part.trim().strip_prefix("refresh_token="))
}

pub async fn refresh(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = refresh_token_from_cookie(&headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"code":"UNAUTHORIZED","message":"refresh token required"})),
        )
            .into_response();
    };

    let hash = refresh_hash(token);
    let mut tx =
        match state.pool.begin().await {
            Ok(v) => v,
            Err(_) => return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
            )
                .into_response(),
        };

    let row = sqlx::query(
        "UPDATE refresh_tokens rt \
         SET used_at=now() \
         WHERE rt.token_hash=$1 \
           AND rt.used_at IS NULL \
           AND rt.revoked_at IS NULL \
           AND rt.expires_at > now() \
         RETURNING rt.id, rt.user_id, rt.family_id",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await;

    let Ok(Some(row)) = row else {
        let reuse = sqlx::query(
            "SELECT rt.family_id, rt.user_id, rt.used_at, rt.revoked_at, rt.expires_at \
             FROM refresh_tokens rt WHERE rt.token_hash=$1",
        )
        .bind(&hash)
        .fetch_optional(&mut *tx)
        .await;

        if let Ok(Some(reuse_row)) = reuse {
            let family: Uuid = reuse_row.try_get("family_id").unwrap_or_default();
            let user_id: i64 = reuse_row.try_get("user_id").unwrap_or(0);
            let revoke =
                sqlx::query("UPDATE refresh_tokens SET revoked_at=now() WHERE family_id=$1")
                    .bind(family)
                    .execute(&mut *tx)
                    .await;
            if revoke.is_ok() {
                let _ = crate::audit::record(
                    &mut tx,
                    Some(user_id),
                    "auth.refresh_reuse",
                    "refresh_token",
                    None,
                    ip(&headers).as_deref(),
                    serde_json::json!({}),
                )
                .await;
            }
        }

        tx.commit().await.ok();
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"code":"UNAUTHORIZED","message":"refresh token invalid"})),
        )
            .into_response();
    };

    let user_id: i64 = row.try_get("user_id").unwrap_or(0);
    let family: Uuid = row.try_get("family_id").unwrap_or_default();
    let role_row = sqlx::query("SELECT role,is_active,must_change_password FROM users WHERE id=$1")
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await;
    let Ok(Some(role_row)) = role_row else {
        let _ = tx.rollback().await;
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"code":"UNAUTHORIZED","message":"refresh token invalid"})),
        )
            .into_response();
    };
    let active: bool = role_row.try_get("is_active").unwrap_or(false);
    if !active {
        let _ = sqlx::query("UPDATE refresh_tokens SET revoked_at=now() WHERE family_id=$1")
            .bind(family)
            .execute(&mut *tx)
            .await;
        tx.commit().await.ok();
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"code":"UNAUTHORIZED","message":"user inactive"})),
        )
            .into_response();
    }
    let role: String = role_row.try_get("role").unwrap_or_default();

    let new_refresh = Uuid::new_v4().simple().to_string() + &Uuid::new_v4().simple().to_string();
    let new_hash = refresh_hash(&new_refresh);
    let expires = chrono::Utc::now() + chrono::Duration::days(7);
    let inserted = sqlx::query(
        "INSERT INTO refresh_tokens (user_id,family_id,token_hash,expires_at) VALUES ($1,$2,$3,$4)",
    )
    .bind(user_id)
    .bind(family)
    .bind(new_hash)
    .bind(expires)
    .execute(&mut *tx)
    .await;
    if inserted.is_err() {
        let _ = tx.rollback().await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"refresh rotation failed"})),
        )
            .into_response();
    }

    let access = match access_token(&state, user_id, &role) {
        Ok(v) => v,
        Err(_) => {
            let _ = tx.rollback().await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(
                    serde_json::json!({"code":"CONFIG_ERROR","message":"JWT configuration error"}),
                ),
            )
                .into_response();
        }
    };

    let _ = crate::audit::record(
        &mut tx,
        Some(user_id),
        "auth.refresh",
        "refresh_token",
        None,
        ip(&headers).as_deref(),
        serde_json::json!({}),
    )
    .await;
    if tx.commit().await.is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"refresh rotation failed"})),
        )
            .into_response();
    }

    let mut response = (
        StatusCode::OK,
        Json(serde_json::json!({"access_token":access,"role":role})),
    )
        .into_response();
    response.headers_mut().append(
        SET_COOKIE,
        refresh_cookie(&state, &new_refresh).parse().unwrap(),
    );
    response
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    user: AuthenticatedUser,
) -> Response {
    let ip = ip(&headers);
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at=now() WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(user.id)
    .execute(&state.pool)
    .await
    .ok();
    audit(
        &state,
        Some(user.id),
        "logout",
        ip.as_deref(),
        serde_json::json!({}),
    )
    .await;
    let mut response = (StatusCode::OK, Json(serde_json::json!({"ok":true}))).into_response();
    response.headers_mut().append(
        SET_COOKIE,
        "refresh_token=; HttpOnly; SameSite=Strict; Path=/api/auth; Max-Age=0"
            .parse()
            .unwrap(),
    );
    response
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let unauthorized = || {
            (
                StatusCode::UNAUTHORIZED,
                Json(
                    serde_json::json!({"code":"UNAUTHORIZED","message":"authentication required"}),
                ),
            )
                .into_response()
        };

        let Some(value) = parts.headers.get("authorization") else {
            return Err(unauthorized());
        };
        let Ok(value) = value.to_str() else {
            return Err(unauthorized());
        };
        let Some(token) = value.strip_prefix("Bearer ") else {
            return Err(unauthorized());
        };
        let key = DecodingKey::from_secret(state.jwt_secret.as_bytes()).ok();
        let Some(key) = key else {
            return Err(unauthorized());
        };
        let Ok(decoded) = decode::<Claims>(token, &key, &Validation::default()) else {
            return Err(unauthorized());
        };

        let row = sqlx::query(
            "SELECT id,email,full_name,role,is_active,must_change_password FROM users WHERE id=$1",
        )
        .bind(decoded.claims.sub)
        .fetch_optional(&state.pool)
        .await;

        let row = match row {
            Ok(Some(row)) => row,
            Ok(None) => return Err(unauthorized()),
            Err(_) => {
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database unavailable"})),
                )
                    .into_response());
            }
        };

        let is_active: bool = row.try_get("is_active").unwrap_or(false);
        if !is_active {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"code":"UNAUTHORIZED","message":"user inactive"})),
            )
                .into_response());
        }

        let user = AuthenticatedUser {
            id: row.try_get("id").unwrap_or(0),
            email: row.try_get("email").unwrap_or_default(),
            full_name: row.try_get("full_name").unwrap_or_default(),
            role: row.try_get("role").unwrap_or_default(),
            must_change_password: row.try_get("must_change_password").unwrap_or(false),
        };

        if user.must_change_password {
            let path = parts.uri.path();
            let allowed = matches!(
                path,
                "/api/auth/me" | "/api/auth/password" | "/api/auth/logout"
            );
            if !allowed {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({"code":"PASSWORD_CHANGE_REQUIRED","message":"password change required"})),
                )
                    .into_response());
            }
        }

        Ok(user)
    }
}

async fn access_denied(state: &AppState, parts: &Parts, user: &AuthenticatedUser) -> Response {
    if let Ok(mut conn) = state.pool.acquire().await {
        let ip = parts.headers.get("x-real-ip").and_then(|v| v.to_str().ok());
        let _ = crate::audit::record(
            &mut conn,
            Some(user.id),
            "access.denied",
            "http",
            Some(parts.uri.path()),
            ip,
            serde_json::json!({"required_role": "role group", "actual_role": user.role}),
        )
        .await;
    }
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({"code":"FORBIDDEN","message":"роль не разрешена"})),
    )
        .into_response()
}

impl FromRequestParts<AppState> for SupplierAccess {
    type Rejection = Response;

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
    type Rejection = Response;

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
    type Rejection = Response;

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
    type Rejection = Response;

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

pub fn hash_password(password: &str) -> Result<String, String> {
    if password.len() < 8 {
        return Err("password must be at least 8 characters".into());
    }
    let salt = SaltString::generate(&mut rand_core::OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| e.to_string())?
        .to_string())
}

fn verify_password(password: &str, hash: &str) -> bool {
    let parsed = match PasswordHash::new(hash) {
        Ok(v) => v,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

fn refresh_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn refresh_cookie(state: &AppState, token: &str) -> String {
    let secure = if state.cookie_secure { "; Secure" } else { "" };
    format!(
        "refresh_token={token}; HttpOnly; SameSite=Strict; Path=/api/auth; Max-Age={};{}",
        7 * 24 * 60 * 60,
        secure.trim_start()
    )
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

async fn record_failed_login(state: &AppState, email: &str, ip: &str) {
    let _ = sqlx::query("INSERT INTO login_attempts (email, ip) VALUES ($1,$2)")
        .bind(email)
        .bind(ip)
        .execute(&state.pool)
        .await;
}
