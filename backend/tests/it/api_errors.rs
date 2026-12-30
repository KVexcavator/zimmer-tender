use app::{AppState, Storage, auth::hash_password, http::router};
use axum::{body::Body, http::Request};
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
