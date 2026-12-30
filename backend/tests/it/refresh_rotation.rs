use app::{AppState, Storage, http::router};
use axum::{
    body::Body,
    http::{Request, StatusCode, header::SET_COOKIE},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use tower::ServiceExt;
use uuid::Uuid;

fn refresh_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn access_token(secret: &str, sub: i64, exp: usize) -> String {
    encode(
        &Header::default(),
        &serde_json::json!({"sub":sub,"role":"supplier","exp":exp,"iat":1767225600usize}),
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
        jwt_secret: "refresh_rotation_test_secret_32bytes!".to_string(),
        cookie_secure: false,
    }
}

async fn insert_user(pool: &PgPool) -> i64 {
    sqlx::query(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ($1,$2,$3,'supplier',true,false) RETURNING id",
    )
    .bind(format!("refresh-{}@example.kz", Uuid::new_v4()))
    .bind("not-used")
    .bind("Refresh Test")
    .fetch_one(pool)
    .await
    .unwrap()
    .try_get("id")
    .unwrap()
}

async fn insert_refresh(pool: &PgPool, user_id: i64, token: &str) -> Uuid {
    let family = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id,family_id,token_hash,expires_at) VALUES ($1,$2,$3,now()+interval '7 days')",
    )
    .bind(user_id)
    .bind(family)
    .bind(refresh_hash(token))
    .execute(pool)
    .await
    .unwrap();
    family
}

fn refresh_request(token: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/auth/refresh")
        .header("cookie", format!("refresh_token={token}"))
        .body(Body::empty())
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn refresh_rotation_rotates_once(pool: PgPool) {
    let user_id = insert_user(&pool).await;
    let old_token = Uuid::new_v4().simple().to_string();
    insert_refresh(&pool, user_id, &old_token).await;
    let state = test_state(pool).await;

    let first = router(state.clone())
        .oneshot(refresh_request(&old_token))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert!(first.headers().contains_key(SET_COOKIE));

    let second = router(state)
        .oneshot(refresh_request(&old_token))
        .await
        .unwrap();
    assert_eq!(second.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn refresh_reuse_revokes_family(pool: PgPool) {
    let user_id = insert_user(&pool).await;
    let old_token = Uuid::new_v4().simple().to_string();
    let family = insert_refresh(&pool, user_id, &old_token).await;
    let state = test_state(pool.clone()).await;

    let first = router(state.clone())
        .oneshot(refresh_request(&old_token))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);

    let reused = router(state)
        .oneshot(refresh_request(&old_token))
        .await
        .unwrap();
    assert_eq!(reused.status(), StatusCode::UNAUTHORIZED);

    let revoked: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM refresh_tokens WHERE family_id=$1 AND revoked_at IS NOT NULL",
    )
    .bind(family)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(revoked >= 1);

    let reuse_events: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM audit_log WHERE action='auth.refresh_reuse'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(reuse_events >= 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn refresh_parallel_has_one_success(pool: PgPool) {
    let user_id = insert_user(&pool).await;
    let old_token = Uuid::new_v4().simple().to_string();
    insert_refresh(&pool, user_id, &old_token).await;
    let state = test_state(pool).await;

    let app = router(state);
    let left = app.clone().oneshot(refresh_request(&old_token));
    let right = app.oneshot(refresh_request(&old_token));
    let (left, right) = tokio::join!(left, right);

    let statuses = [left.unwrap().status(), right.unwrap().status()];
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::OK)
            .count(),
        1
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn logout_revokes_refresh_family(pool: PgPool) {
    let user_id = insert_user(&pool).await;
    let token = Uuid::new_v4().simple().to_string();
    let family = insert_refresh(&pool, user_id, &token).await;
    let state = test_state(pool.clone()).await;
    let secret = state.jwt_secret.clone();

    let response = router(state)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(
                    "authorization",
                    format!("Bearer {}", access_token(&secret, user_id, 4102444800)),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM refresh_tokens WHERE family_id=$1 AND revoked_at IS NULL",
    )
    .bind(family)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(active, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn expired_and_foreign_signature_access_are_rejected(pool: PgPool) {
    let user_id = insert_user(&pool).await;
    let state = test_state(pool).await;
    let secret = state.jwt_secret.clone();

    let expired = router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header(
                    "authorization",
                    format!("Bearer {}", access_token(&secret, user_id, 1)),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);

    let foreign = router(state)
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header(
                    "authorization",
                    format!(
                        "Bearer {}",
                        access_token("completely_other_secret_minimum_32", user_id, 4102444800)
                    ),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn inactive_user_and_expired_refresh_are_rejected(pool: PgPool) {
    let user_id = insert_user(&pool).await;
    sqlx::query("UPDATE users SET is_active=false WHERE id=$1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    let inactive_token = Uuid::new_v4().simple().to_string();
    insert_refresh(&pool, user_id, &inactive_token).await;
    let state = test_state(pool.clone()).await;

    let inactive = router(state.clone())
        .oneshot(refresh_request(&inactive_token))
        .await
        .unwrap();
    assert_eq!(inactive.status(), StatusCode::UNAUTHORIZED);

    sqlx::query("UPDATE users SET is_active=true WHERE id=$1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    let expired_token = Uuid::new_v4().simple().to_string();
    let family = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id,family_id,token_hash,expires_at) VALUES ($1,$2,$3,now()-interval '1 minute')",
    )
    .bind(user_id)
    .bind(family)
    .bind(refresh_hash(&expired_token))
    .execute(&pool)
    .await
    .unwrap();

    let expired = router(state)
        .oneshot(refresh_request(&expired_token))
        .await
        .unwrap();
    assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);
}
