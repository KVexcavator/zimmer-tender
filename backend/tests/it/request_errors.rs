use std::time::Duration;

use app::{AppState, ErrorLog, Storage, auth::hash_password, http::router};
use axum::{body::Body, http::Request};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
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
        jwt_secret: "request_errors_test_secret_minimum_32".to_string(),
        cookie_secure: false,
    }
}

async fn insert_user(pool: &PgPool, email: &str, role: &str) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,'Test User',$3,true,false) RETURNING id",
    )
    .bind(email)
    .bind(hash_password("Password1!").unwrap())
    .bind(role)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn request_errors_use_common_format(pool: PgPool) {
    let admin = insert_user(&pool, "a@example.kz", "admin").await;
    let manager = insert_user(&pool, "m@example.kz", "manager").await;
    let supplier = insert_user(&pool, "s@example.kz", "supplier").await;
    let state = test_state(pool.clone()).await;
    let admin = token(&state.jwt_secret, admin, "admin");
    let manager = token(&state.jwt_secret, manager, "manager");
    let supplier = token(&state.jwt_secret, supplier, "supplier");

    // Все обработчики с телом запроса.
    let with_body = [
        ("POST", "/api/auth/register", ""),
        ("POST", "/api/auth/login", ""),
        ("POST", "/api/auth/password", admin.as_str()),
        ("PUT", "/api/supplier/profile", supplier.as_str()),
        ("POST", "/api/suppliers/1/decision", manager.as_str()),
        ("POST", "/api/admin/users", admin.as_str()),
        ("PATCH", "/api/admin/users/1", admin.as_str()),
    ];
    let json_type = "application/json";
    let huge = format!("{{\"email\":\"{}\"}}", "a".repeat(300 * 1024));
    let mut cases = Vec::new();
    for (method, uri, jwt) in with_body {
        for (kind, body, status, code) in [
            (json_type, "{", 400, "BAD_REQUEST"),
            (json_type, "", 400, "BAD_REQUEST"),
            (json_type, "[1]", 400, "BAD_REQUEST"),
            (
                json_type,
                r#"{"email":5,"name":5,"status":5}"#,
                400,
                "BAD_REQUEST",
            ),
            (json_type, r#"{"x":["\u0000"]}"#, 400, "BAD_REQUEST"),
            (json_type, huge.as_str(), 413, "PAYLOAD_TOO_LARGE"),
            ("text/plain", "{}", 415, "UNSUPPORTED_MEDIA_TYPE"),
        ] {
            cases.push((method, uri, jwt, kind, body, status, code));
        }
    }
    let nul = r#"{"email":"n@example.kz","password":"Password1!","full_name":"И\u0000"}"#;
    let route = "ROUTE_NOT_FOUND";
    let method = "METHOD_NOT_ALLOWED";
    let long_id = "/api/suppliers/99999999999999999999";
    let reset = "/api/admin/users/x/reset-password";
    let id = "BAD_REQUEST";
    let a = admin.as_str();
    let m = manager.as_str();
    cases.extend([
        ("POST", "/api/auth/register", "", json_type, nul, 400, id),
        ("GET", "/api/suppliers/abc", m, json_type, "", 400, id),
        ("GET", long_id, m, json_type, "", 400, id),
        (
            "POST",
            "/api/suppliers/x/decision",
            m,
            json_type,
            "{}",
            400,
            id,
        ),
        ("PATCH", "/api/admin/users/x", a, json_type, "{}", 400, id),
        ("POST", reset, a, json_type, "", 400, id),
        ("GET", "/api/nothing", "", json_type, "", 404, route),
        ("GET", "/", "", json_type, "", 404, route),
        ("DELETE", "/api/auth/login", "", json_type, "", 405, method),
    ]);

    for (method, uri, jwt, kind, body, status, code) in cases {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", kind)
            .header("authorization", format!("Bearer {jwt}"))
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router(state.clone()).oneshot(request).await.unwrap();
        let case = format!("{method} {uri} {kind} {:.60}", body);
        assert_eq!(response.status().as_u16(), status, "{case}");
        assert_eq!(response.headers().contains_key("allow"), status == 405);
        let id = response.headers()["x-request-id"].clone();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let answer: Value = serde_json::from_slice(&bytes).expect(&case);
        assert_eq!(answer["code"], code, "{case}");
        assert_eq!(answer["request_id"], id.to_str().unwrap(), "{case}");
    }
    let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 3);
}

#[sqlx::test(migrations = "./migrations")]
async fn request_errors_busy_pool_answers_503_in_five_seconds(pool: PgPool) {
    let options = pool.connect_options();
    let url = format!(
        "postgresql://zimmer_test:change_test_password@{}:{}/{}",
        options.get_host(),
        options.get_port(),
        options.get_database().unwrap()
    );
    let busy = app::db::connect(&url).await.unwrap();
    let mut held = Vec::new();
    for _ in 0..10 {
        held.push(busy.acquire().await.unwrap());
    }
    let state = test_state(busy.clone()).await;
    let request = Request::post("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"email":"a","password":"b"}"#))
        .unwrap();
    let started = std::time::Instant::now();
    let response = router(state).oneshot(request).await.unwrap();
    assert_eq!(response.status().as_u16(), 503);
    assert!((4..8).contains(&started.elapsed().as_secs()));
    drop(held);
    busy.close().await;
}

#[sqlx::test(migrations = "./migrations")]
async fn request_errors_shutdown_finishes_started_request_and_log(pool: PgPool) {
    insert_user(&pool, "a@example.kz", "admin").await;
    let mut state = test_state(pool.clone()).await;
    let (errors, writer) = ErrorLog::start_with_writer(pool.clone());
    state.errors = errors;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(app::server::serve(listener, state, writer, async move {
        stopped.await.ok();
    }));

    // Вход ждёт запертую таблицу, в это время приходит сигнал остановки.
    let mut lock = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE users IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *lock)
        .await
        .unwrap();
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let body = json!({"email": "a@example.kz", "password": "Password1!"}).to_string();
    let request = format!(
        "POST /api/auth/login HTTP/1.1\r\nHost: test\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    stop.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!server.is_finished());
    // Новые соединения уже не принимаются.
    assert!(tokio::net::TcpStream::connect(address).await.is_err());

    // Начатый запрос заканчивается сбоем: сбой должен попасть в журнал до выхода.
    sqlx::query("ALTER TABLE users RENAME TO broken")
        .execute(&mut *lock)
        .await
        .unwrap();
    lock.commit().await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 500"), "{answer}");
    server.await.unwrap().unwrap();
    let saved: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM error_log")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(saved, 1);
}
