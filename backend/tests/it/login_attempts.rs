use app::{AppState, Storage, http::router};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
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
        jwt_secret: "login_attempt_test_secret_minimum_32".to_string(),
        cookie_secure: false,
    }
}

fn login_request(email: &str, ip: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .header("x-real-ip", ip)
        .body(Body::from(format!(
            "{{\"email\":\"{email}\",\"password\":\"WrongPassword1!\"}}"
        )))
        .unwrap()
}

async fn insert_attempts(pool: &PgPool, email: &str, ip: &str, count: i64, age_minutes: i64) {
    for _ in 0..count {
        sqlx::query(
            "INSERT INTO login_attempts (email,ip,attempted_at) VALUES ($1,$2,now()-($3 * interval '1 minute'))",
        )
        .bind(email)
        .bind(ip)
        .bind(age_minutes)
        .execute(pool)
        .await
        .unwrap();
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn login_attempt_sixth_pair_is_rate_limited(pool: PgPool) {
    let email = "limited@example.kz";
    let ip = "192.0.2.10";
    insert_attempts(&pool, email, ip, 5, 1).await;
    let state = test_state(pool).await;

    let response = router(state)
        .oneshot(login_request(email, ip))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrations = "./migrations")]
async fn login_attempt_other_ip_is_not_rate_limited(pool: PgPool) {
    let email = "limited-other-ip@example.kz";
    insert_attempts(&pool, email, "192.0.2.11", 5, 1).await;
    let state = test_state(pool).await;

    let response = router(state)
        .oneshot(login_request(email, "192.0.2.12"))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn login_attempt_window_expires(pool: PgPool) {
    let email = "expired-window@example.kz";
    let ip = "192.0.2.13";
    insert_attempts(&pool, email, ip, 5, 16).await;
    let state = test_state(pool).await;

    let response = router(state)
        .oneshot(login_request(email, ip))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
