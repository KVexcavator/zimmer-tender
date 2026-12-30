use app::{
    AppState, Storage,
    auth::hash_password,
    http::{handle_failures, router},
};
use axum::{Router, body::Body, http::Request, routing::get};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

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
        jwt_secret: "api_errors_test_secret_minimum_32".to_string(),
        cookie_secure: false,
    }
}

const PASSWORD: &str = "Password1!";

async fn insert_user(pool: &PgPool, email: &str, hash: &str) {
    sqlx::query(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,'Test User','manager',true,false)",
    )
    .bind(email)
    .bind(hash)
    .execute(pool)
    .await
    .unwrap();
}

/// Вход с верным паролем. Возвращает статус и тело ответа.
async fn login(state: &AppState, email: &str) -> (u16, String) {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(format!(
            "{{\"email\":\"{email}\",\"password\":\"{PASSWORD}\"}}"
        )))
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn code(body: &str) -> Value {
    serde_json::from_str::<Value>(body).unwrap()["code"].clone()
}

#[sqlx::test(migrations = "./migrations")]
async fn api_errors_broken_attempt_counter_closes_login(pool: PgPool) {
    insert_user(&pool, "a@example.kz", &hash_password(PASSWORD).unwrap()).await;
    let state = test_state(pool.clone()).await;
    assert_eq!(login(&state, "a@example.kz").await.0, 200);

    sqlx::query("DROP TABLE login_attempts")
        .execute(&pool)
        .await
        .unwrap();
    let (status, body) = login(&state, "a@example.kz").await;
    assert_eq!(status, 500);
    assert_eq!(code(&body), "INTERNAL_ERROR");
    assert!(!body.contains("login_attempts"), "причина в ответе: {body}");
}

#[sqlx::test(migrations = "./migrations")]
async fn api_errors_broken_hash_is_not_a_wrong_password(pool: PgPool) {
    insert_user(&pool, "b@example.kz", "broken").await;
    let state = test_state(pool.clone()).await;

    let (status, body) = login(&state, "b@example.kz").await;
    assert_eq!((status, code(&body)), (500, "INTERNAL_ERROR".into()));
    let attempts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM login_attempts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(attempts, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn api_errors_lost_database_is_temporary(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    pool.close().await;

    let (status, body) = login(&state, "c@example.kz").await;
    assert_eq!((status, code(&body)), (503, "SERVICE_UNAVAILABLE".into()));
}

#[sqlx::test(migrations = "./migrations")]
async fn api_errors_panic_does_not_stop_server(pool: PgPool) {
    async fn fail() -> &'static str {
        panic!("secret {}", 1)
    }
    let app = handle_failures(
        Router::new()
            .route("/fail", get(fail))
            .route("/ok", get(|| async { "ok" })),
        app::ErrorLog::start(pool.clone()),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await });

    // Одно соединение на оба запроса: после паники оно должно остаться живым.
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let first = exchange(&mut stream, "/fail", "}").await;
    assert!(first.starts_with("HTTP/1.1 500"), "{first}");
    assert!(first.contains(r#""code":"INTERNAL_ERROR""#), "{first}");
    assert!(!first.contains("secret"), "причина в ответе: {first}");
    let second = exchange(&mut stream, "/ok", "\r\n\r\nok").await;
    assert!(second.starts_with("HTTP/1.1 200"), "{second}");
    server.abort();

    let cause: String = loop {
        let saved = sqlx::query_scalar("SELECT cause FROM error_log")
            .fetch_optional(&pool)
            .await
            .unwrap();
        match saved {
            Some(cause) => break cause,
            None => tokio::time::sleep(std::time::Duration::from_millis(20)).await,
        }
    };
    assert_eq!(cause, "паника: secret 1");
}

/// Отправляет запрос и читает ответ до ожидаемого конца.
async fn exchange(stream: &mut tokio::net::TcpStream, path: &str, end: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let request = format!("GET {path} HTTP/1.1\r\nHost: test\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    while !answer.ends_with(end) {
        let mut buffer = [0; 1024];
        let size = stream.read(&mut buffer).await.unwrap();
        assert!(size > 0, "соединение закрыто: {answer}");
        answer.push_str(std::str::from_utf8(&buffer[..size]).unwrap());
    }
    answer
}
