use std::time::Duration;

use app::{AppState, Storage, http::router};
use axum::{body::Body, http::Request};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::{PgPool, Row, postgres::PgPoolOptions};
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
        jwt_secret: "error_log_test_secret_minimum_32".to_string(),
        cookie_secure: false,
    }
}

struct Answer {
    status: u16,
    header_id: String,
    body: Value,
}

async fn send(state: &AppState, method: &str, uri: &str, jwt: &str, body: Value) -> Answer {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {jwt}"))
        .header("cookie", "refresh_token=secret-cookie")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let header_id = response.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_string();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    Answer {
        status,
        header_id,
        body: serde_json::from_slice(&bytes).unwrap(),
    }
}

async fn insert_manager(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
         VALUES ('m@example.kz','not-used','Менеджер','manager',true,false) RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Запись идёт в фоне, поэтому тест её ждёт.
async fn saved(pool: &PgPool, request_id: &str) -> sqlx::postgres::PgRow {
    for _ in 0..500 {
        let row =
            sqlx::query("SELECT *, error_log::text AS whole FROM error_log WHERE request_id=$1")
                .bind(request_id)
                .fetch_optional(pool)
                .await
                .unwrap();
        if let Some(row) = row {
            return row;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("сбой {request_id} не записан");
}

async fn count(pool: &PgPool, table: &'static str) -> i64 {
    let sql = match table {
        "audit_log" => "SELECT COUNT(*) FROM audit_log",
        _ => "SELECT COUNT(*) FROM error_log",
    };
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn error_log_keeps_failure_with_the_number_user_sees(pool: PgPool) {
    let manager = insert_manager(&pool).await;
    let app = crate::app_role::pool(&pool).await;
    let state = test_state(app).await;
    let jwt = token(&state.jwt_secret, manager, "manager");

    // Ошибки ввода и отказы сбоями не считаются.
    for (method, uri, jwt, status) in [
        ("POST", "/api/auth/register", "", 400),
        ("GET", "/api/auth/me", "bad", 401),
        ("GET", "/api/admin/users", jwt.as_str(), 403),
        ("GET", "/api/suppliers/999", jwt.as_str(), 404),
    ] {
        let body = json!({"email": "", "password": "", "full_name": ""});
        let answer = send(&state, method, uri, jwt, body).await;
        assert_eq!(answer.status, status, "{uri}");
        assert_eq!(answer.body["request_id"], answer.header_id.as_str());
    }
    let audited = count(&pool, "audit_log").await;

    sqlx::query("ALTER TABLE suppliers RENAME TO broken")
        .execute(&pool)
        .await
        .unwrap();
    let uri = "/api/suppliers?key=secret-query";
    let answer = send(&state, "GET", uri, &jwt, json!({"password": "secret-body"})).await;
    assert_eq!(answer.status, 500);
    assert_eq!(answer.body["request_id"], answer.header_id.as_str());
    assert!(!answer.body.to_string().contains("suppliers"));

    let row = saved(&pool, &answer.header_id).await;
    assert_eq!(row.get::<String, _>("source"), "api");
    assert_eq!(row.get::<String, _>("code"), "INTERNAL_ERROR");
    assert_eq!(row.get::<String, _>("method"), "GET");
    assert_eq!(row.get::<String, _>("path"), "/api/suppliers");
    assert_eq!(row.get::<i64, _>("user_id"), manager);
    let cause: String = row.get("cause");
    assert!(
        cause.contains("42P01") && cause.contains("suppliers"),
        "{cause}"
    );
    let whole: String = row.get("whole");
    assert!(
        !whole.contains("secret") && !whole.contains(&jwt),
        "{whole}"
    );

    // Очередь одна и по порядку: прошлые четыре ответа записались бы раньше.
    assert_eq!(count(&pool, "error_log").await, 1);
    assert_eq!(count(&pool, "audit_log").await, audited);
}

#[sqlx::test(migrations = "./migrations")]
async fn error_log_has_no_user_data_from_postgres_detail(pool: PgPool) {
    // DETAIL такой ошибки содержит всю строку: email и хеш пароля.
    sqlx::query("ALTER TABLE users ADD CONSTRAINT no_ivan CHECK (full_name <> 'Иван')")
        .execute(&pool)
        .await
        .unwrap();
    let state = test_state(pool.clone()).await;
    let body = json!({"email": "ivan@example.kz", "password": "Password1!", "full_name": "Иван"});
    let answer = send(&state, "POST", "/api/auth/register", "", body).await;
    assert_eq!(answer.status, 500);

    let row = saved(&pool, &answer.header_id).await;
    let cause: String = row.get("cause");
    assert!(
        cause.contains("23514") && cause.contains("no_ivan"),
        "{cause}"
    );
    let whole: String = row.get("whole");
    for secret in ["ivan@", "argon2", "Иван", "Password1!"] {
        assert!(!whole.contains(secret), "{secret}: {whole}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn error_log_reports_lost_access_denied_event(pool: PgPool) {
    let manager = insert_manager(&pool).await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, manager, "manager");
    sqlx::query("ALTER TABLE audit_log RENAME TO broken")
        .execute(&pool)
        .await
        .unwrap();

    let answer = send(&state, "GET", "/api/admin/users", &jwt, json!({})).await;
    assert_eq!(answer.status, 403);
    let cause: String = saved(&pool, &answer.header_id).await.get("cause");
    assert!(cause.contains("access.denied"), "{cause}");
}

#[sqlx::test(migrations = "./migrations")]
async fn error_log_waits_until_database_returns(pool: PgPool) {
    // Порт, на котором пока никого нет: база недоступна.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let real = pool.connect_options();
    let database = format!("{}:{}", real.get_host(), real.get_port());
    let broken = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(300))
        .connect_lazy_with(real.as_ref().clone().host("127.0.0.1").port(port));
    let state = test_state(broken).await;

    let jwt = token(&state.jwt_secret, 7, "manager");
    let answer = send(&state, "GET", "/api/auth/me", &jwt, json!({})).await;
    assert_eq!(answer.status, 503);
    assert_eq!(answer.body["code"], "SERVICE_UNAVAILABLE");
    // Первая попытка записи успевает провалиться.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(count(&pool, "error_log").await, 0);

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .unwrap();
    let proxy = tokio::spawn(async move {
        loop {
            let (mut client, _) = listener.accept().await.unwrap();
            let mut server = tokio::net::TcpStream::connect(&database).await.unwrap();
            tokio::spawn(async move {
                tokio::io::copy_bidirectional(&mut client, &mut server)
                    .await
                    .ok();
            });
        }
    });
    let row = saved(&pool, &answer.header_id).await;
    assert_eq!(row.get::<String, _>("code"), "SERVICE_UNAVAILABLE");
    assert_eq!(row.get::<i64, _>("user_id"), 7);
    state.pool.close().await;
    proxy.abort();
}

#[sqlx::test(migrations = "./migrations")]
async fn error_log_is_purged_by_age_and_never_edited(pool: PgPool) {
    let app = crate::app_role::pool(&pool).await;
    for (id, age) in [("old", 31), ("fresh", 29)] {
        sqlx::query(
            "INSERT INTO error_log (request_id,occurred_at,source,code,cause,app_version) \
             VALUES ($1,now()-make_interval(days => $2),'api','INTERNAL_ERROR','тест','0')",
        )
        .bind(id)
        .bind(age)
        .execute(&app)
        .await
        .unwrap();
    }
    assert_eq!(app::error_log::purge(&app, 30).await.unwrap(), 1);
    let left: Vec<String> = sqlx::query_scalar("SELECT request_id FROM error_log")
        .fetch_all(&app)
        .await
        .unwrap();
    assert_eq!(left, ["fresh"]);

    let error = sqlx::query("UPDATE error_log SET cause='другая'")
        .execute(&app)
        .await
        .unwrap_err();
    // 42501: недостаточно прав.
    assert_eq!(error.as_database_error().unwrap().code().unwrap(), "42501");
}

#[sqlx::test(migrations = "./migrations")]
async fn error_log_scheduler_survives_failed_purge(pool: PgPool) {
    // Удаление ломается триггером, а запись о сбое проходит.
    sqlx::raw_sql(
        "CREATE FUNCTION fail() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'purge is broken'; END $$; \
         CREATE TRIGGER fail BEFORE DELETE ON error_log \
         FOR EACH STATEMENT EXECUTE FUNCTION fail()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let scheduler = tokio::spawn(app::scheduler::run(pool.clone(), 30));
    let mut row = None;
    for _ in 0..500 {
        row = sqlx::query("SELECT source,cause FROM error_log")
            .fetch_optional(&pool)
            .await
            .unwrap();
        if row.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let row = row.unwrap();
    assert_eq!(row.get::<String, _>("source"), "scheduler");
    assert!(row.get::<String, _>("cause").contains("purge is broken"));
    assert!(!scheduler.is_finished());
    scheduler.abort();
}
