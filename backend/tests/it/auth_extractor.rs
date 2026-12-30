use app::{AppState, Storage, http::router};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::Value;
use sqlx::{PgPool, Row};
use tower::ServiceExt;

fn token(secret: &str, sub: i64, role: &str) -> String {
    encode(
        &Header::default(),
        &serde_json::json!({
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
        jwt_secret: "auth_extractor_test_secret_minimum_32".to_string(),
        cookie_secure: false,
    }
}

async fn insert_user(
    pool: &PgPool,
    email: &str,
    role: &str,
    active: bool,
    must_change: bool,
) -> i64 {
    sqlx::query(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
    )
    .bind(email)
    .bind("not-used")
    .bind("Test User")
    .bind(role)
    .bind(active)
    .bind(must_change)
    .fetch_one(pool)
    .await
    .unwrap()
    .try_get("id")
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn auth_extractor_reads_role_from_database(pool: PgPool) {
    let user_id = insert_user(
        &pool,
        "extractor-db-role@example.kz",
        "supplier",
        true,
        false,
    )
    .await;
    let state = test_state(pool).await;
    let secret = state.jwt_secret.clone();
    let response = router(state)
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, user_id, "admin")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["role"], "supplier");
}

#[sqlx::test(migrations = "./migrations")]
async fn auth_extractor_rejects_inactive_user(pool: PgPool) {
    let user_id = insert_user(
        &pool,
        "extractor-inactive@example.kz",
        "supplier",
        false,
        false,
    )
    .await;
    let state = test_state(pool).await;
    let secret = state.jwt_secret.clone();
    let response = router(state)
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, user_id, "supplier")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn auth_extractor_enforces_password_change(pool: PgPool) {
    let user_id = insert_user(&pool, "extractor-change@example.kz", "supplier", true, true).await;
    let state = test_state(pool).await;
    let secret = state.jwt_secret.clone();

    let allowed = router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, user_id, "supplier")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(allowed.status(), StatusCode::OK);

    let forbidden = router(state)
        .oneshot(
            Request::builder()
                .uri("/api/supplier/profile")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, user_id, "supplier")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    let body = axum::body::to_bytes(forbidden.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["code"], "PASSWORD_CHANGE_REQUIRED");
}
