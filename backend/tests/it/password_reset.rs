use app::{AppState, Storage, http::router};
use axum::{body::Body, http::Request};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use tower::ServiceExt;

fn token(secret: &str, sub: i64, role: &str) -> String {
    encode(
        &Header::default(),
        &json!({
            "sub": sub,
            "role": role,
            "exp": 4102444800usize,
            "iat": 1767225600usize
        }),
        &EncodingKey::from_secret(secret.as_bytes()).unwrap(),
    )
    .unwrap()
}

async fn test_state(pool: PgPool) -> AppState {
    let storage = Storage::connect(
        &std::env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:8333".to_string()),
        &std::env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
        &std::env::var("S3_BUCKET").unwrap_or_else(|_| "zimmer-tender".to_string()),
        &std::env::var("S3_ACCESS_KEY").unwrap_or_else(|_| "zimmer_access".to_string()),
        &std::env::var("S3_SECRET_KEY").unwrap_or_else(|_| "zimmer_secret".to_string()),
    )
    .await
    .expect("test S3 must be available");

    AppState {
        errors: app::ErrorLog::start(pool.clone()),
        pool,
        database_url: std::env::var("DATABASE_URL").unwrap_or_default(),
        storage,
        jwt_secret: "password_reset_test_secret_min_32".to_string(),
        cookie_secure: false,
    }
}

async fn insert_user(pool: &PgPool, email: &str, role: &str) -> i64 {
    sqlx::query(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,$3,$4,true,false) RETURNING id",
    )
    .bind(email)
    .bind("not-used")
    .bind("Test User")
    .bind(role)
    .fetch_one(pool)
    .await
    .unwrap()
    .try_get("id")
    .unwrap()
}

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// Возвращает статус, тело и значение refresh-cookie, если сервер её выставил.
async fn send(
    state: &AppState,
    method: &str,
    uri: &str,
    auth: &[(&str, String)],
    body: Value,
) -> (u16, Value, Option<String>) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    for (name, value) in auth {
        request = request.header(*name, value);
    }
    let response = router(state.clone())
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let cookie = response
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    (status, body_json(response).await, cookie)
}

fn bearer(jwt: &str) -> [(&'static str, String); 1] {
    [("authorization", format!("Bearer {jwt}"))]
}

async fn login(state: &AppState, email: &str, password: &str) -> (u16, Value, Option<String>) {
    let body = json!({"email": email, "password": password});
    send(state, "POST", "/api/auth/login", &[], body).await
}

#[sqlx::test(migrations = "./migrations")]
async fn password_reset_full_chain(pool: PgPool) {
    let admin_id = insert_user(&pool, "reset-admin@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let admin = token(&state.jwt_secret, admin_id, "admin");
    let email = "reset-manager@example.kz";

    // Новый сотрудник входит, но до смены пароля ничего не может.
    let body = json!({
        "email": email, "password": "Initial123!", "full_name": "Менеджер", "role": "manager"
    });
    let (status, created, _) =
        send(&state, "POST", "/api/admin/users", &bearer(&admin), body).await;
    assert_eq!(status, 201);
    let id = created["id"].as_i64().unwrap();
    let (status, session, _) = login(&state, email, "Initial123!").await;
    assert_eq!(status, 200);
    assert_eq!(session["must_change_password"], true);
    let jwt = session["access_token"].as_str().unwrap().to_string();
    let (status, _, _) = send(&state, "GET", "/api/suppliers", &bearer(&jwt), json!({})).await;
    assert_eq!(status, 403);
    let body = json!({"current_password": "Initial123!", "password": "Working123!"});
    let (status, _, _) = send(&state, "POST", "/api/auth/password", &bearer(&jwt), body).await;
    assert_eq!(status, 200);
    let (status, _, old_cookie) = login(&state, email, "Working123!").await;
    assert_eq!(status, 200);

    // Сброс.
    let uri = format!("/api/admin/users/{id}/reset-password");
    let (status, reset, _) = send(&state, "POST", &uri, &bearer(&admin), json!({})).await;
    assert_eq!(status, 200);
    let temporary = reset["temporary_password"].as_str().unwrap().to_string();

    // Старые пароль и refresh не работают, старый access упирается в смену пароля.
    assert_eq!(login(&state, email, "Working123!").await.0, 401);
    let cookie = [("cookie", old_cookie.unwrap())];
    let (status, _, _) = send(&state, "POST", "/api/auth/refresh", &cookie, json!({})).await;
    assert_eq!(status, 401);
    let (status, _, _) = send(&state, "GET", "/api/suppliers", &bearer(&jwt), json!({})).await;
    assert_eq!(status, 403);

    // Вход с временным паролем → 403 → смена → доступ.
    let (status, session, _) = login(&state, email, &temporary).await;
    assert_eq!(status, 200);
    assert_eq!(session["must_change_password"], true);
    let jwt = session["access_token"].as_str().unwrap().to_string();
    let (status, denied, _) = send(&state, "GET", "/api/suppliers", &bearer(&jwt), json!({})).await;
    assert_eq!(status, 403);
    assert_eq!(denied["code"], "PASSWORD_CHANGE_REQUIRED");
    let body = json!({"current_password": temporary, "password": "Changed123!"});
    let (status, _, _) = send(&state, "POST", "/api/auth/password", &bearer(&jwt), body).await;
    assert_eq!(status, 200);
    let (status, _, _) = send(&state, "GET", "/api/suppliers", &bearer(&jwt), json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(login(&state, email, &temporary).await.0, 401);
    let (status, session, _) = login(&state, email, "Changed123!").await;
    assert_eq!(status, 200);
    assert_eq!(session["must_change_password"], false);

    // В журнале есть автор и объект, но нет паролей.
    let (actor, object): (Option<i64>, Option<String>) = sqlx::query_as(
        "SELECT actor_id,object_id FROM audit_log WHERE action='auth.password_reset'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((actor, object), (Some(admin_id), Some(id.to_string())));
    for secret in [
        temporary.as_str(),
        "Initial123!",
        "Working123!",
        "Changed123!",
    ] {
        let leaked: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM audit_log a WHERE strpos(a::text, $1) > 0")
                .bind(secret)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(leaked, 0);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn password_reset_rejects_self_and_unknown_user(pool: PgPool) {
    let admin_id = insert_user(&pool, "reset-self@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let admin = token(&state.jwt_secret, admin_id, "admin");

    for (id, expected) in [(admin_id, 409), (999_999, 404)] {
        let uri = format!("/api/admin/users/{id}/reset-password");
        let (status, _, _) = send(&state, "POST", &uri, &bearer(&admin), json!({})).await;
        assert_eq!(status, expected);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn password_reset_audit_failure_rolls_back(pool: PgPool) {
    let admin_id = insert_user(&pool, "reset-rollback@example.kz", "admin").await;
    let target = insert_user(&pool, "reset-target@example.kz", "manager").await;
    sqlx::query(
        "ALTER TABLE audit_log ADD CONSTRAINT reject_reset CHECK (action <> 'auth.password_reset')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let state = test_state(pool.clone()).await;
    let admin = token(&state.jwt_secret, admin_id, "admin");

    let uri = format!("/api/admin/users/{target}/reset-password");
    let (status, response, _) = send(&state, "POST", &uri, &bearer(&admin), json!({})).await;
    assert_eq!(status, 500);
    assert!(response.get("temporary_password").is_none());
    let (hash, must_change): (String, bool) =
        sqlx::query_as("SELECT password_hash,must_change_password FROM users WHERE id=$1")
            .bind(target)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((hash.as_str(), must_change), ("not-used", false));
}

#[sqlx::test(migrations = "./migrations")]
async fn password_change_requires_current_and_revokes_other_sessions(pool: PgPool) {
    let user_id = insert_user(&pool, "change@example.kz", "manager").await;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2")
        .bind(app::auth::hash_password("Current123!").unwrap())
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    let state = test_state(pool.clone()).await;
    let (_, session, own) = login(&state, "change@example.kz", "Current123!").await;
    let (_, _, other) = login(&state, "change@example.kz", "Current123!").await;
    let (own, other) = (own.unwrap(), other.unwrap());
    let auth = [
        (
            "authorization",
            format!("Bearer {}", session["access_token"].as_str().unwrap()),
        ),
        ("cookie", own.clone()),
    ];
    let uri = "/api/auth/password";

    // Неверный текущий пароль, тот же пароль, короткий пароль: ничего не меняется.
    for (current, new, code) in [
        ("Wrong12345!", "Changed123!", "INVALID_CURRENT_PASSWORD"),
        ("Current123!", "Current123!", "VALIDATION_ERROR"),
        ("Current123!", "short", "VALIDATION_ERROR"),
    ] {
        let body = json!({"current_password": current, "password": new});
        let (status, response, _) = send(&state, "POST", uri, &auth, body).await;
        assert_eq!(status, 400);
        assert_eq!(response["code"], code);
    }

    let body = json!({"current_password": "Current123!", "password": "Changed123!"});
    let (status, _, _) = send(&state, "POST", uri, &auth, body).await;
    assert_eq!(status, 200);

    let cookie = [("cookie", own)];
    let (status, _, _) = send(&state, "POST", "/api/auth/refresh", &cookie, json!({})).await;
    assert_eq!(status, 200, "own session survives");
    let cookie = [("cookie", other)];
    let (status, _, _) = send(&state, "POST", "/api/auth/refresh", &cookie, json!({})).await;
    assert_eq!(status, 401, "other session is revoked");
}

#[sqlx::test(migrations = "./migrations")]
async fn password_change_limits_guessing(pool: PgPool) {
    let user_id = insert_user(&pool, "guess@example.kz", "manager").await;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2")
        .bind(app::auth::hash_password("Current123!").unwrap())
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    let state = test_state(pool.clone()).await;
    let auth = bearer(&token(&state.jwt_secret, user_id, "manager"));

    for expected in [400, 400, 400, 400, 400, 429] {
        let body = json!({"current_password": "Wrong12345!", "password": "Changed123!"});
        let (status, _, _) = send(&state, "POST", "/api/auth/password", &auth, body).await;
        assert_eq!(status, expected);
    }
}
