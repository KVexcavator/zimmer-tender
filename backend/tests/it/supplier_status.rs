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
        jwt_secret: "supplier_status_test_secret_min_32".to_string(),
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

const STATUSES: [&str; 5] = ["incomplete", "pending", "accredited", "rejected", "blocked"];
const NAME: &str = "ТОО Статус";
const BIN: &str = "770100000020";

/// Приводит единственного поставщика теста к нужному статусу с прежним решением.
async fn reset_supplier(pool: &PgPool, user_id: i64, status: &str) -> i64 {
    let company = (status != "incomplete").then_some((NAME, BIN));
    let decided = matches!(status, "accredited" | "rejected" | "blocked");
    sqlx::query_scalar(
        "INSERT INTO suppliers (user_id,name,bin,address,phone,status,decision_reason,decided_at) \
         VALUES ($1,$2,$3,'Адрес','111',$4,$5,CASE WHEN $5 IS NULL THEN NULL ELSE now() END) \
         ON CONFLICT (user_id) DO UPDATE SET name=EXCLUDED.name, bin=EXCLUDED.bin, \
         address=EXCLUDED.address, phone=EXCLUDED.phone, status=EXCLUDED.status, \
         decision_reason=EXCLUDED.decision_reason, decided_at=EXCLUDED.decided_at RETURNING id",
    )
    .bind(user_id)
    .bind(company.map(|c| c.0))
    .bind(company.map(|c| c.1))
    .bind(status)
    .bind(decided.then_some("Прежнее решение"))
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn stored(pool: &PgPool, user_id: i64) -> (String, Option<String>, String) {
    sqlx::query_as("SELECT status,decision_reason,phone FROM suppliers WHERE user_id=$1")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_status_decision_transitions(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let supplier = insert_user(&pool, "status-supplier@example.kz", "supplier").await;
    let manager_id = insert_user(&pool, "status-manager@example.kz", "manager").await;
    let manager = bearer(&token(&state.jwt_secret, manager_id, "manager"));
    let allowed = [
        ("pending", "accredited"),
        ("pending", "rejected"),
        ("accredited", "blocked"),
        ("blocked", "accredited"),
    ];

    for from in STATUSES {
        for to in STATUSES.into_iter().chain(["unknown"]) {
            let id = reset_supplier(&pool, supplier, from).await;
            let uri = format!("/api/suppliers/{id}/decision");
            let body = json!({"status": to, "reason": "Новое решение"});
            let (status, _) = send(&state, "POST", &uri, &manager, body).await;
            let (now, reason, _) = stored(&pool, supplier).await;
            if allowed.contains(&(from, to)) {
                assert_eq!((status, now.as_str()), (200, to), "{from} -> {to}");
                assert_eq!(reason.as_deref(), Some("Новое решение"));
            } else {
                assert_eq!((status, now.as_str()), (409, from), "{from} -> {to}");
                assert_ne!(reason.as_deref(), Some("Новое решение"));
            }
        }
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_status_profile_edits(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let supplier = insert_user(&pool, "edit-supplier@example.kz", "supplier").await;
    let auth = bearer(&token(&state.jwt_secret, supplier, "supplier"));
    let edit = |name: &str, bin: &str, address: &str, phone: &str| json!({"name": name, "bin": bin, "address": address, "phone": phone});
    let same = || edit(NAME, BIN, "Адрес", "111");
    let phone = || edit(NAME, BIN, "Адрес", "222");
    let address = || edit(NAME, BIN, "Новый адрес", "111");
    let spaces = || edit("  ТОО Статус ", BIN, "Адрес", "111");
    let name = || edit("ТОО Другое", BIN, "Адрес", "111");
    let bin = || edit(NAME, "770100000021", "Адрес", "111");

    for (from, body, code, to) in [
        ("incomplete", same(), 200, "pending"),
        ("pending", phone(), 200, "pending"),
        ("pending", bin(), 200, "pending"),
        ("accredited", same(), 200, "accredited"),
        ("accredited", phone(), 200, "accredited"),
        ("accredited", address(), 200, "accredited"),
        ("accredited", spaces(), 200, "accredited"),
        ("accredited", name(), 200, "pending"),
        ("accredited", bin(), 200, "pending"),
        ("rejected", phone(), 200, "pending"),
        ("rejected", name(), 200, "pending"),
        ("blocked", phone(), 409, "blocked"),
        ("blocked", bin(), 409, "blocked"),
    ] {
        reset_supplier(&pool, supplier, from).await;
        let case = format!("{from} {body}");
        let new_phone = body["phone"].as_str().unwrap().to_string();
        let (status, _) = send(&state, "PUT", "/api/supplier/profile", &auth, body).await;
        let (now, reason, stored_phone) = stored(&pool, supplier).await;
        assert_eq!((status, now.as_str()), (code, to), "{case}");
        let expected = (to != "pending").then_some("Прежнее решение");
        assert_eq!(reason.as_deref(), expected, "{case}");
        let expected = if code == 200 { &new_phone } else { "111" };
        assert_eq!(stored_phone, expected, "{case}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn supplier_status_parallel_decisions_have_one_winner(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let supplier = insert_user(&pool, "race-supplier@example.kz", "supplier").await;
    let manager_id = insert_user(&pool, "race-manager@example.kz", "manager").await;
    let manager = bearer(&token(&state.jwt_secret, manager_id, "manager"));

    for _ in 0..10 {
        let id = reset_supplier(&pool, supplier, "pending").await;
        let uri = format!("/api/suppliers/{id}/decision");
        let decide = |to: &str| {
            let body = json!({"status": to, "reason": "Гонка"});
            send(&state, "POST", &uri, &manager, body)
        };
        let (a, b) = tokio::join!(decide("accredited"), decide("rejected"));
        let winner = if a.0 == 200 { "accredited" } else { "rejected" };
        let mut codes = [a.0, b.0];
        codes.sort();
        assert_eq!(codes, [200, 409]);
        assert_eq!(stored(&pool, supplier).await.0, winner);
    }
}
