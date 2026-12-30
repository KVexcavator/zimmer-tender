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
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::openapi::ErrorResponse;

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

fn database_error() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
    )
}

/// Пишет событие в транзакции вызывающего: нет записи в журнале, нет и действия.
async fn audit(
    conn: &mut sqlx::PgConnection,
    actor: Option<i64>,
    action: &str,
    headers: &HeaderMap,
    details: serde_json::Value,
) -> Result<(), sqlx::Error> {
    crate::audit::record(
        conn,
        actor,
        action,
        "auth",
        None,
        ip(headers).as_deref(),
        details,
    )
    .await
    .map(|_| ())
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    ),
    security(())
)]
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
    if body.email.trim().is_empty() || body.full_name.trim().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({"code":"VALIDATION_ERROR","message":"email and full_name are required"}),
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
                Json(serde_json::json!({"code":"CONFLICT","message":"email already exists"})),
            ));
        }
        Err(_) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
            ));
        }
    };
    sqlx::query("INSERT INTO suppliers (user_id,status) VALUES ($1,'incomplete')")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"code":"DATABASE_ERROR","message":"database error"})),
            )
        })?;
    audit(
        &mut tx,
        Some(user_id),
        "auth.register",
        &headers,
        serde_json::json!({"supplier":"incomplete"}),
    )
    .await
    .map_err(|_| database_error())?;
    tx.commit().await.map_err(|_| database_error())?;
    Ok((
        StatusCode::CREATED,
        Json(RegisterResponse {
            id: user_id,
            status: "incomplete".to_string(),
        }),
    )
        .into_response())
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    ),
    security(())
)]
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
            return match record_failed_login(&state, None, &email, &client_ip, &headers).await {
                Ok(()) => wrong,
                Err(_) => database_error().into_response(),
            };
        }
        Err(_) => return database_error().into_response(),
    };
    let id: i64 = row.try_get("id").unwrap_or(0);
    let hash: String = row.try_get("password_hash").unwrap_or_default();
    let role: String = row.try_get("role").unwrap_or_default();
    let active: bool = row.try_get("is_active").unwrap_or(false);
    if !active || !verify_password(&body.password, &hash) {
        return match record_failed_login(&state, Some(id), &email, &client_ip, &headers).await {
            Ok(()) => wrong,
            Err(_) => database_error().into_response(),
        };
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
    let Ok(mut tx) = state.pool.begin().await else {
        return database_error().into_response();
    };
    let inserted = sqlx::query(
        "INSERT INTO refresh_tokens (user_id,family_id,token_hash,expires_at) VALUES ($1,$2,$3,$4)",
    )
    .bind(id)
    .bind(family)
    .bind(hash)
    .bind(expires)
    .execute(&mut *tx)
    .await;
    if inserted.is_err()
        || audit(
            &mut tx,
            Some(id),
            "auth.login",
            &headers,
            serde_json::json!({"role":role}),
        )
        .await
        .is_err()
        || tx.commit().await.is_err()
    {
        return database_error().into_response();
    }
    let must_change: bool = row.try_get("must_change_password").unwrap_or(false);
    let mut response = (
        StatusCode::OK,
        Json(LoginResponse {
            access_token: access,
            must_change_password: must_change,
            role,
        }),
    )
        .into_response();
    response.headers_mut().append(
        SET_COOKIE,
        refresh_cookie(&state, &refresh).parse().unwrap(),
    );
    response
}

#[utoipa::path(
    get,
    path = "/api/auth/me",
    tag = "auth",
    summary = "Текущий пользователь",
    responses(
        (status = 200, description = "Пользователь", body = MeResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn me(State(_state): State<AppState>, user: AuthenticatedUser) -> Response {
    (
        StatusCode::OK,
        Json(MeResponse {
            id: user.id,
            email: user.email,
            full_name: user.full_name,
            role: user.role,
            must_change_password: user.must_change_password,
        }),
    )
        .into_response()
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn password(
    State(state): State<AppState>,
    headers: HeaderMap,
    user: AuthenticatedUser,
    Json(body): Json<PasswordRequest>,
) -> Response {
    let db_error = || database_error().into_response();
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
        if insert_login_attempt(&mut tx, &email, &client_ip)
            .await
            .is_err()
            || tx.commit().await.is_err()
        {
            return db_error();
        }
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

    if audit(
        &mut tx,
        Some(user.id),
        "auth.password_change",
        &headers,
        serde_json::json!({}),
    )
    .await
    .is_err()
        || tx.commit().await.is_err()
    {
        return db_error();
    }
    (StatusCode::OK, Json(OkResponse { ok: true })).into_response()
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
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    ),
    security(("refresh_cookie" = []))
)]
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

    let row = match row {
        Ok(row) => row,
        Err(_) => return database_error().into_response(),
    };
    let Some(row) = row else {
        // Повтор: токен уже обменяли. Просроченный или отозванный токен кражей не считается.
        let reuse: Result<Option<(Uuid, i64)>, _> = sqlx::query_as(
            "SELECT family_id,user_id FROM refresh_tokens \
             WHERE token_hash=$1 AND used_at IS NOT NULL",
        )
        .bind(&hash)
        .fetch_optional(&mut *tx)
        .await;
        match reuse {
            Ok(None) => {}
            Ok(Some((family, user_id))) => {
                let revoked = sqlx::query(
                    "UPDATE refresh_tokens SET revoked_at=now() \
                     WHERE family_id=$1 AND revoked_at IS NULL",
                )
                .bind(family)
                .execute(&mut *tx)
                .await;
                if revoked.is_err()
                    || crate::audit::record(
                        &mut tx,
                        Some(user_id),
                        "auth.refresh_reuse",
                        "refresh_token",
                        None,
                        ip(&headers).as_deref(),
                        serde_json::json!({}),
                    )
                    .await
                    .is_err()
                    || tx.commit().await.is_err()
                {
                    return database_error().into_response();
                }
            }
            Err(_) => return database_error().into_response(),
        }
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

    if crate::audit::record(
        &mut tx,
        Some(user_id),
        "auth.refresh",
        "refresh_token",
        None,
        ip(&headers).as_deref(),
        serde_json::json!({}),
    )
    .await
    .is_err()
        || tx.commit().await.is_err()
    {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"DATABASE_ERROR","message":"refresh rotation failed"})),
        )
            .into_response();
    }

    let mut response = (
        StatusCode::OK,
        Json(RefreshResponse {
            access_token: access,
            role,
        }),
    )
        .into_response();
    response.headers_mut().append(
        SET_COOKIE,
        refresh_cookie(&state, &new_refresh).parse().unwrap(),
    );
    response
}

#[utoipa::path(
    post,
    path = "/api/auth/logout",
    tag = "auth",
    summary = "Выход из всех сессий",
    responses(
        (status = 200, description = "Сессии отозваны", body = OkResponse),
        (status = 401, description = "Нет действующего токена", body = ErrorResponse),
        (status = 500, description = "Ошибка сервера, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    user: AuthenticatedUser,
) -> Response {
    let Ok(mut tx) = state.pool.begin().await else {
        return database_error().into_response();
    };
    let revoked = sqlx::query(
        "UPDATE refresh_tokens SET revoked_at=now() WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(user.id)
    .execute(&mut *tx)
    .await;
    if revoked.is_err()
        || audit(
            &mut tx,
            Some(user.id),
            "auth.logout",
            &headers,
            serde_json::json!({}),
        )
        .await
        .is_err()
        || tx.commit().await.is_err()
    {
        return database_error().into_response();
    }
    let mut response = (StatusCode::OK, Json(OkResponse { ok: true })).into_response();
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
    // Данные не меняются, поэтому при сбое журнала отказ остаётся отказом, а ошибка идёт в лог.
    let recorded = async {
        let mut conn = state.pool.acquire().await?;
        crate::audit::record(
            &mut conn,
            Some(user.id),
            "access.denied",
            "http",
            Some(parts.uri.path()),
            ip(&parts.headers).as_deref(),
            serde_json::json!({"method": parts.method.as_str(), "actual_role": user.role}),
        )
        .await
    }
    .await;
    if let Err(error) = recorded {
        tracing::error!(%error, user_id = user.id, "access.denied was not recorded");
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
        "auth.login_failed",
        headers,
        serde_json::json!({}),
    )
    .await?;
    tx.commit().await
}
