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
        jwt_secret: "error_view_test_secret_minimum_32".to_string(),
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

async fn get(state: &AppState, jwt: &str, query: &str) -> (u16, Value) {
    let request = Request::builder()
        .uri(format!("/api/admin/errors{query}"))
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

/// Номера обращений на странице.
fn requests(page: &Value) -> Vec<&str> {
    let items = page["items"].as_array().unwrap();
    items
        .iter()
        .map(|e| e["request_id"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn error_view_filters(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    sqlx::query(
        "INSERT INTO error_log \
         (request_id,occurred_at,source,code,method,path,user_id,cause,app_version) VALUES \
         ('aaaa0001','2026-03-10 18:59:59Z','api','INTERNAL_ERROR','GET','/api/suppliers',$1,'первая','1'), \
         ('aaaa0002','2026-03-10 19:00:00Z','api','SERVICE_UNAVAILABLE','POST','/api/auth/login',NULL,'вторая','1'), \
         ('aaaa0003','2026-03-11 18:59:59Z','scheduler','SERVICE_UNAVAILABLE',NULL,NULL,NULL,'третья','1'), \
         ('aaaa0004','2026-03-11 19:00:00Z','api','INTERNAL_ERROR','GET','/api/x',999,'четвёртая','1')",
    )
    .bind(admin)
    .execute(&pool)
    .await
    .unwrap();
    // Под ролью приложения, как в Docker.
    let state = test_state(crate::app_role::pool(&pool).await).await;
    let jwt = token(&state.jwt_secret, admin, "admin");

    let cases = [
        ("", vec!["aaaa0004", "aaaa0003", "aaaa0002", "aaaa0001"]),
        ("?request_id=aaaa0002", vec!["aaaa0002"]),
        ("?request_id=aaaa", vec![]),
        ("?source=scheduler", vec!["aaaa0003"]),
        ("?code=INTERNAL_ERROR", vec!["aaaa0004", "aaaa0001"]),
        (
            "?from=2026-03-11&to=2026-03-11",
            vec!["aaaa0003", "aaaa0002"],
        ),
        ("?source=api&code=SERVICE_UNAVAILABLE", vec!["aaaa0002"]),
    ];
    for (query, expected) in cases {
        let (status, page) = get(&state, &jwt, query).await;
        assert_eq!(status, 200, "{query}: {page}");
        assert_eq!(requests(&page), expected, "{query}");
    }

    let (_, page) = get(&state, &jwt, "?request_id=aaaa0001").await;
    let shown = &page["items"][0];
    assert_eq!(shown["user_email"], "admin@example.kz");
    assert_eq!(shown["path"], "/api/suppliers");
    assert_eq!(shown["cause"], "первая");
    // Пользователя уже нет в базе, а номер остался.
    let (_, page) = get(&state, &jwt, "?request_id=aaaa0004").await;
    assert_eq!(page["items"][0]["user_id"], 999);
    assert!(page["items"][0]["user_name"].is_null());

    for bad in [
        "?source=x",
        "?code=x",
        "?request_id=%00",
        "?to=9999-01-01",
        "?x=1",
    ] {
        let (status, body) = get(&state, &jwt, bad).await;
        assert_eq!(
            (status, &body["code"]),
            (400, &json!("BAD_REQUEST")),
            "{bad}"
        );
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn error_view_pages_have_no_gaps_when_log_grows(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin, "admin");
    let add = "INSERT INTO error_log (request_id,occurred_at,source,code,cause,app_version) \
               SELECT $1 || n, now(), 'api', 'INTERNAL_ERROR', '', '1' FROM generate_series(1,70) n";
    sqlx::query(add).bind("old").execute(&pool).await.unwrap();

    let (_, first) = get(&state, &jwt, "").await;
    sqlx::query(add).bind("new").execute(&pool).await.unwrap();
    let (_, second) = get(&state, &jwt, &format!("?before={}", first["next"])).await;
    assert!(second["next"].is_null());

    let seen = [requests(&first), requests(&second)].concat();
    let expected: Vec<String> = (1..=70).rev().map(|n| format!("old{n}")).collect();
    assert_eq!(seen, expected);
}

/// Номер из ответа с ошибкой приводит к её причине.
#[sqlx::test(migrations = "./migrations")]
async fn error_view_finds_failure_by_number_from_response(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin, "admin");
    sqlx::query("ALTER TABLE audit_log RENAME TO audit_log_broken")
        .execute(&pool)
        .await
        .unwrap();
    let request = Request::builder()
        .uri("/api/admin/audit")
        .header("authorization", format!("Bearer {jwt}"))
        .body(Body::empty())
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), 500);
    let number = response.headers()["x-request-id"].to_str().unwrap();

    // Запись идёт в фоне.
    let query = format!("?request_id={number}");
    let mut page = json!({"items": []});
    for _ in 0..100 {
        page = get(&state, &jwt, &query).await.1;
        if !requests(&page).is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let shown = &page["items"][0];
    assert_eq!(shown["request_id"], number);
    assert_eq!(shown["user_id"], admin);
    assert!(shown["cause"].as_str().unwrap().contains("audit_log"));
}
