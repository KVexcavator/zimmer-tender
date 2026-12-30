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
        jwt_secret: "audit_view_test_secret_minimum_32".to_string(),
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
        .uri(format!("/api/admin/audit{query}"))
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

/// Номера записей со всех страниц.
fn ids(page: &Value) -> Vec<i64> {
    let items = page["items"].as_array().unwrap();
    items.iter().map(|e| e["id"].as_i64().unwrap()).collect()
}

async fn event(
    pool: &PgPool,
    at: &str,
    actor: Option<i64>,
    action: &str,
    object: (&str, Option<String>),
) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO audit_log (at,actor_id,action,object_type,object_id,ip,details) \
         VALUES ($1::text::timestamptz,$2,$3,$4,$5,'192.0.2.1','{\"a\":1}') RETURNING id",
    )
    .bind(at)
    .bind(actor)
    .bind(action)
    .bind(object.0)
    .bind(object.1)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_view_filters(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    let manager = insert_user(&pool, "manager@example.kz", "manager").await;
    let user = insert_user(&pool, "supplier@example.kz", "supplier").await;
    let supplier: i64 = sqlx::query_scalar(
        "INSERT INTO suppliers (user_id,name,bin,status) \
         VALUES ($1,'ТОО Журнал','770100000050','pending') RETURNING id",
    )
    .bind(user)
    .fetch_one(&pool)
    .await
    .unwrap();
    // Под ролью приложения, как в Docker.
    let state = test_state(crate::app_role::pool(&pool).await).await;
    let jwt = token(&state.jwt_secret, admin, "admin");

    let on_supplier = ("supplier", Some(supplier.to_string()));
    let on_admin = ("user", Some(admin.to_string()));
    // 19:00 UTC это уже полночь следующего дня в Казахстане.
    let login = event(
        &pool,
        "2026-03-10 18:59:59Z",
        Some(admin),
        "auth.login",
        ("auth", None),
    )
    .await;
    let failed = event(
        &pool,
        "2026-03-10 19:00:00Z",
        None,
        "auth.login_failed",
        ("auth", None),
    )
    .await;
    let refresh = event(
        &pool,
        "2026-03-11 05:00:00Z",
        Some(admin),
        "auth.refresh",
        ("refresh_token", None),
    )
    .await;
    let update = event(
        &pool,
        "2026-03-11 18:59:59Z",
        Some(admin),
        "user.update",
        on_admin,
    )
    .await;
    let decision = event(
        &pool,
        "2026-03-11 19:00:00Z",
        Some(manager),
        "supplier.decision",
        on_supplier,
    )
    .await;

    let cases = [
        (String::new(), vec![decision, update, failed, login]),
        (
            "?refreshes=true".into(),
            vec![decision, update, refresh, failed, login],
        ),
        ("?action=auth.refresh".into(), vec![refresh]),
        ("?action=supplier.decision".into(), vec![decision]),
        (format!("?actor={admin}"), vec![update, login]),
        ("?object_type=auth".into(), vec![failed, login]),
        (
            format!("?object_type=supplier&object_id={supplier}"),
            vec![decision],
        ),
        ("?object_type=supplier&object_id=0".into(), vec![]),
        ("?from=2026-03-11".into(), vec![decision, update, failed]),
        ("?to=2026-03-10".into(), vec![login]),
        (
            "?from=2026-03-11&to=2026-03-11".into(),
            vec![update, failed],
        ),
        (
            format!("?actor={admin}&from=2026-03-11&refreshes=true"),
            vec![update, refresh],
        ),
        (format!("?before={update}"), vec![failed, login]),
    ];
    for (query, expected) in cases {
        let (status, page) = get(&state, &jwt, &query).await;
        assert_eq!(status, 200, "{query}: {page}");
        assert_eq!(ids(&page), expected, "{query}");
        assert!(page["next"].is_null(), "{query}");
    }

    let (_, page) = get(&state, &jwt, "?action=supplier.decision").await;
    let shown = &page["items"][0];
    assert_eq!(shown["actor_email"], "manager@example.kz");
    assert_eq!(shown["object_name"], "ТОО Журнал");
    assert_eq!(shown["details"], json!({"a": 1}));
    assert_eq!(shown["at"], "2026-03-11T19:00:00+00:00");
    let (_, page) = get(&state, &jwt, "?action=auth.login_failed").await;
    assert!(page["items"][0]["actor_id"].is_null());

    for bad in [
        "?actor=x",
        "?action=nothing",
        "?object_type=nothing",
        "?object_id=%00",
        "?from=2026-13-01",
        "?from=-9999-01-01",
        "?to=9999-01-01",
        "?unknown=1",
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
async fn audit_view_pages_have_no_gaps_when_log_grows(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin, "admin");
    let add = "INSERT INTO audit_log (action,object_type) SELECT 'auth.login','auth' \
               FROM generate_series(1,$1) RETURNING id";
    let mut expected: Vec<i64> = sqlx::query_scalar(add)
        .bind(120)
        .fetch_all(&pool)
        .await
        .unwrap();
    expected.sort_unstable_by(|a, b| b.cmp(a));

    let mut seen = Vec::new();
    let mut query = String::new();
    let mut sizes = Vec::new();
    loop {
        let (_, page) = get(&state, &jwt, &query).await;
        sizes.push(ids(&page).len());
        seen.extend(ids(&page));
        // Пока администратор листает, появляются новые записи.
        sqlx::query(add).bind(7).execute(&pool).await.unwrap();
        let Some(next) = page["next"].as_i64() else {
            break;
        };
        query = format!("?before={next}");
    }
    assert_eq!(sizes, [50, 50, 20]);
    assert_eq!(seen, expected);
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_view_exactly_one_page_has_no_next(pool: PgPool) {
    let admin = insert_user(&pool, "admin@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin, "admin");
    sqlx::query(
        "INSERT INTO audit_log (action,object_type) \
         SELECT 'auth.login','auth' FROM generate_series(1,50)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (_, page) = get(&state, &jwt, "").await;
    assert_eq!(ids(&page).len(), 50);
    assert!(page["next"].is_null());
}
