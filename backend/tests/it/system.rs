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
        jwt_secret: "system_test_secret_minimum_32".to_string(),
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

async fn get(state: &AppState, jwt: &str) -> (u16, Value) {
    let request = Request::builder()
        .uri("/api/admin/system")
        .header("authorization", format!("Bearer {jwt}"))
        .body(Body::empty())
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[sqlx::test(migrations = "./migrations")]
async fn system_reports_scheduler_storage_and_failures(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    // Под ролью приложения, как в Docker.
    let app = crate::app_role::pool(&pool).await;
    let mut state = test_state(app.clone()).await;
    let jwt = token(&state.jwt_secret, admin, "admin");

    let (status, body) = get(&state, &jwt).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["storage_ok"], true);
    assert_eq!(body["scheduler_ok"], false);
    assert!(body["scheduler_seen_at"].is_null());
    assert_eq!(body["failures_last_day"], 0);
    assert!(body["db_version"].as_str().unwrap().starts_with("18"));

    // Настоящий планировщик отмечается сразу после запуска.
    let scheduler = tokio::spawn(app::scheduler::run(app, 30));
    let mut body = Value::Null;
    for _ in 0..100 {
        body = get(&state, &jwt).await.1;
        if body["scheduler_ok"] == true {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    scheduler.abort();
    assert_eq!(body["scheduler_ok"], true);
    assert!(body["scheduler_seen_at"].is_string());

    for (age, alive) in [(140, true), (160, false)] {
        sqlx::query("UPDATE service_heartbeats SET at = now() - make_interval(secs => $1)")
            .bind(f64::from(age))
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(get(&state, &jwt).await.1["scheduler_ok"], alive, "{age}");
    }

    sqlx::query(
        "INSERT INTO error_log (request_id,occurred_at,source,code,cause,app_version) \
         SELECT 'x', now() - make_interval(hours => h), 'api', 'INTERNAL_ERROR', '', '1' \
         FROM unnest(ARRAY[1, 23, 25]) h",
    )
    .execute(&pool)
    .await
    .unwrap();
    state.storage.bucket = "no-such-bucket".to_string();
    let (status, body) = get(&state, &jwt).await;
    assert_eq!(status, 200);
    assert_eq!(body["failures_last_day"], 2);
    assert_eq!(body["storage_ok"], false);
}

/// Без базы нельзя проверить права, поэтому подробностей нет.
#[sqlx::test(migrations = "./migrations")]
async fn system_needs_database(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin, "admin");
    pool.close().await;
    let (status, body) = get(&state, &jwt).await;
    assert_eq!(
        (status, &body["code"]),
        (503, &json!("SERVICE_UNAVAILABLE"))
    );
}

/// Процессы, которые запустились одновременно на пустом хранилище, не мешают друг другу.
#[sqlx::test(migrations = "./migrations")]
async fn system_storage_is_created_once_by_many(pool: PgPool) {
    let client = test_state(pool).await.storage.client;
    let bucket = format!("race-{}", uuid::Uuid::new_v4().simple());
    let endpoint =
        std::env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:8333".to_string());
    let key = std::env::var("S3_ACCESS_KEY").unwrap_or_else(|_| "zimmer_access".to_string());
    let secret = std::env::var("S3_SECRET_KEY").unwrap_or_else(|_| "zimmer_secret".to_string());
    let connect = || Storage::connect(&endpoint, "us-east-1", &bucket, &key, &secret);
    let results = tokio::join!(connect(), connect(), connect(), connect(), connect());
    client.delete_bucket().bucket(&bucket).send().await.unwrap();
    for result in [results.0, results.1, results.2, results.3, results.4] {
        assert!(result.is_ok(), "{:?}", result.err());
    }
}
