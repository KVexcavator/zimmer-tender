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
        jwt_secret: "supplier_registration_secret_min_32".to_string(),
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

async fn send(
    state: &AppState,
    method: &str,
    uri: &str,
    auth: &[(&str, String)],
    body: Value,
) -> (u16, Value) {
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
    (response.status().as_u16(), body_json(response).await)
}

fn bearer(jwt: &str) -> [(&'static str, String); 1] {
    [("authorization", format!("Bearer {jwt}"))]
}

/// Регистрирует поставщика и возвращает его id и заголовок авторизации.
async fn register(state: &AppState, email: &str) -> (i64, [(&'static str, String); 1]) {
    let body = json!({"email": email, "password": "Password123!", "full_name": "Поставщик"});
    let (status, response) = send(state, "POST", "/api/auth/register", &[], body).await;
    assert_eq!(status, 201);
    assert_eq!(response["status"], "incomplete");
    let id = response["id"].as_i64().unwrap();
    (id, bearer(&token(&state.jwt_secret, id, "supplier")))
}

const PROFILE: &str = "/api/supplier/profile";

#[sqlx::test(migrations = "./migrations")]
async fn supplier_registers_without_company_then_completes_profile(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (_, auth) = register(&state, "new-supplier@example.kz").await;

    let (status, profile) = send(&state, "GET", PROFILE, &auth, json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(profile["status"], "incomplete");
    assert_eq!(profile["name"], Value::Null);
    assert_eq!(profile["bin"], Value::Null);

    for body in [
        json!({"name": "  ", "bin": "770100000009"}),
        json!({"name": "ТОО Новое", "bin": "123"}),
    ] {
        let (status, _) = send(&state, "PUT", PROFILE, &auth, body).await;
        assert_eq!(status, 400);
    }
    let (_, profile) = send(&state, "GET", PROFILE, &auth, json!({})).await;
    assert_eq!(profile["status"], "incomplete");

    let body = json!({"name": "ТОО Новое", "bin": "770100000009"});
    let (status, response) = send(&state, "PUT", PROFILE, &auth, body).await;
    assert_eq!(status, 200);
    assert_eq!(response["status"], "pending");
    let (_, profile) = send(&state, "GET", PROFILE, &auth, json!({})).await;
    assert_eq!(profile["status"], "pending");
    assert_eq!(profile["bin"], "770100000009");
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_registration_rejects_bad_input_and_taken_email(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    register(&state, "taken@example.kz").await;
    for (email, name, password, expected) in [
        ("TAKEN@example.kz", "Имя", "Password123!", 409),
        (" ", "Имя", "Password123!", 400),
        ("a@example.kz", " ", "Password123!", 400),
        ("a@example.kz", "Имя", "short", 400),
    ] {
        let body = json!({"email": email, "password": password, "full_name": name});
        let (status, _) = send(&state, "POST", "/api/auth/register", &[], body).await;
        assert_eq!(status, expected);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_taken_bin_keeps_profile_incomplete(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (_, first) = register(&state, "first@example.kz").await;
    let (_, second) = register(&state, "second@example.kz").await;
    let body = json!({"name": "ТОО Первое", "bin": "770100000010"});
    assert_eq!(
        send(&state, "PUT", PROFILE, &first, body.clone()).await.0,
        200
    );
    assert_eq!(send(&state, "PUT", PROFILE, &second, body).await.0, 409);
    let (_, profile) = send(&state, "GET", PROFILE, &second, json!({})).await;
    assert_eq!(profile["status"], "incomplete");
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_incomplete_is_listed_but_cannot_be_decided(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let manager_id = insert_user(&pool, "decider@example.kz", "manager").await;
    let manager = bearer(&token(&state.jwt_secret, manager_id, "manager"));
    register(&state, "listed@example.kz").await;

    let (status, list) = send(&state, "GET", "/api/suppliers", &manager, json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["status"], "incomplete");
    assert_eq!(list[0]["bin"], Value::Null);

    let id = list[0]["id"].as_i64().unwrap();
    let uri = format!("/api/suppliers/{id}/decision");
    for target in ["accredited", "rejected", "blocked"] {
        let body = json!({"status": target, "reason": "Проверка"});
        let (status, _) = send(&state, "POST", &uri, &manager, body).await;
        assert_eq!(status, 409, "{target}");
    }
    let uri = format!("/api/suppliers/{id}");
    let (_, card) = send(&state, "GET", &uri, &manager, json!({})).await;
    assert_eq!(card["status"], "incomplete");
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_database_requires_company_outside_incomplete(pool: PgPool) {
    let user_id = insert_user(&pool, "constraint@example.kz", "supplier").await;
    for (name, bin) in [
        (None, None),
        (Some("ТОО"), None),
        (None, Some("770100000011")),
    ] {
        let error = sqlx::query(
            "INSERT INTO suppliers (user_id,name,bin,status) VALUES ($1,$2,$3,'pending')",
        )
        .bind(user_id)
        .bind(name)
        .bind(bin)
        .execute(&pool)
        .await
        .unwrap_err();
        let constraint = error.as_database_error().unwrap().constraint();
        assert_eq!(constraint, Some("suppliers_company_required"));
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_seed_has_incomplete_account(pool: PgPool) {
    app::seed::run(&pool).await.unwrap();
    let statuses: Vec<String> = sqlx::query_scalar("SELECT status FROM suppliers ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        statuses,
        ["accredited", "pending", "rejected", "incomplete"]
    );
}
