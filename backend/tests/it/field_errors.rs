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
        jwt_secret: "field_errors_test_secret_minimum_32".to_string(),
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

/// Метод, адрес, заголовки, тело, ожидаемый статус и поля с ошибками.
type Case<'a> = (
    &'a str,
    &'a str,
    &'a Vec<(&'static str, String)>,
    Value,
    u16,
    Vec<&'a str>,
);

/// Имена полей с ошибками. Сервер отдаёт коды, текстов в ответе нет.
fn fields(response: &Value) -> Vec<&str> {
    assert!(response["code"].is_string(), "{response}");
    assert!(response.to_string().is_ascii(), "{response}");
    let Some(fields) = response.get("fields") else {
        return Vec::new();
    };
    let fields = fields.as_object().unwrap();
    for error in fields.values() {
        match error["code"].as_str().unwrap() {
            "TOO_SHORT" => assert_eq!(error["params"], json!({"min": 8})),
            "BIN_FORMAT" => assert_eq!(error["params"], json!({"length": 12})),
            _ => assert!(error.get("params").is_none(), "{response}"),
        }
    }
    fields.keys().map(String::as_str).collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn field_errors_point_to_form_fields(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let admin_id = insert_user(&pool, "fields-admin@example.kz", "admin").await;
    let manager_id = insert_user(&pool, "fields-manager@example.kz", "manager").await;
    let supplier_id = insert_user(&pool, "fields-supplier@example.kz", "supplier").await;
    let other_id = insert_user(&pool, "fields-other@example.kz", "supplier").await;
    sqlx::query(
        "INSERT INTO suppliers (user_id,name,bin,status) VALUES \
         ($1,NULL,NULL,'incomplete'), ($2,'ТОО Другое','770100000040','pending')",
    )
    .bind(supplier_id)
    .bind(other_id)
    .execute(&pool)
    .await
    .unwrap();
    let auth = |id, role| bearer(&token(&state.jwt_secret, id, role)).to_vec();
    let admin = auth(admin_id, "admin");
    let manager = auth(manager_id, "manager");
    let supplier = auth(supplier_id, "supplier");
    let none = Vec::new();
    let user_uri = format!("/api/admin/users/{manager_id}");
    let self_uri = format!("/api/admin/users/{admin_id}");
    let supplier_row: i64 = sqlx::query_scalar("SELECT id FROM suppliers WHERE user_id=$1")
        .bind(other_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let decision = format!("/api/suppliers/{supplier_row}/decision");
    let taken = "fields-manager@example.kz";

    let cases: Vec<Case> = vec![
        (
            "POST",
            "/api/auth/register",
            &none,
            json!({"email": "нет", "password": "1", "full_name": " "}),
            400,
            vec!["email", "full_name", "password"],
        ),
        (
            "POST",
            "/api/auth/register",
            &none,
            json!({"email": taken, "password": "Password1!", "full_name": "Имя"}),
            409,
            vec!["email"],
        ),
        // Восемь байт, но только четыре символа.
        (
            "POST",
            "/api/auth/register",
            &none,
            json!({"email": "a@example.kz", "password": "абвг", "full_name": "Имя"}),
            400,
            vec!["password"],
        ),
        (
            "PUT",
            "/api/supplier/profile",
            &supplier,
            json!({"name": "", "bin": "12"}),
            400,
            vec!["bin", "name"],
        ),
        (
            "PUT",
            "/api/supplier/profile",
            &supplier,
            json!({"name": "ТОО", "bin": "770100000040"}),
            409,
            vec!["bin"],
        ),
        (
            "POST",
            &decision,
            &manager,
            json!({"status": "accredited", "reason": " "}),
            400,
            vec!["reason"],
        ),
        (
            "POST",
            &decision,
            &manager,
            json!({"status": "blocked", "reason": "Да"}),
            409,
            vec![],
        ),
        (
            "POST",
            "/api/admin/users",
            &admin,
            json!({"email": "", "password": "", "full_name": "", "role": "supplier"}),
            400,
            vec!["email", "full_name", "password", "role"],
        ),
        (
            "POST",
            "/api/admin/users",
            &admin,
            json!({"email": taken, "password": "Password1!", "full_name": "Имя", "role": "expert"}),
            409,
            vec!["email"],
        ),
        (
            "PATCH",
            &user_uri,
            &admin,
            json!({"email": "x", "full_name": ""}),
            400,
            vec!["email", "full_name"],
        ),
        (
            "PATCH",
            &self_uri,
            &admin,
            json!({"is_active": false}),
            409,
            vec![],
        ),
        (
            "PATCH",
            "/api/admin/users/999999",
            &admin,
            json!({"is_active": false}),
            404,
            vec![],
        ),
        ("GET", "/api/admin/users", &manager, json!({}), 403, vec![]),
        ("GET", "/api/admin/users", &none, json!({}), 401, vec![]),
    ];
    for (method, uri, auth, body, status, expected) in cases {
        let (code, response) = send(&state, method, uri, auth, body.clone()).await;
        assert_eq!(code, status, "{method} {uri} {body}: {response}");
        assert_eq!(fields(&response), expected, "{method} {uri} {body}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn field_errors_profile_shows_decision_reason(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let manager_id = insert_user(&pool, "reason-manager@example.kz", "manager").await;
    let user_id = insert_user(&pool, "reason-supplier@example.kz", "supplier").await;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO suppliers (user_id,name,bin,status) \
         VALUES ($1,'ТОО Причина','770100000041','pending') RETURNING id",
    )
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let manager = bearer(&token(&state.jwt_secret, manager_id, "manager"));
    let supplier = bearer(&token(&state.jwt_secret, user_id, "supplier"));

    let uri = format!("/api/suppliers/{id}/decision");
    let body = json!({"status": "rejected", "reason": "Нет лицензии"});
    assert_eq!(send(&state, "POST", &uri, &manager, body).await.0, 200);
    let (status, profile) =
        send(&state, "GET", "/api/supplier/profile", &supplier, json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(profile["decision_reason"], "Нет лицензии");

    let (_, list) = send(&state, "GET", "/api/suppliers", &manager, json!({})).await;
    assert_eq!(list[0]["user_email"], "reason-supplier@example.kz");
    assert_eq!(list[0]["user_name"], "Test User");
}
