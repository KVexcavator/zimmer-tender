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
        jwt_secret: "audit_events_test_secret_minimum_32".to_string(),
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

/// Возвращает статус, тело и значение refresh-cookie, если сервер её выставил.
async fn send(
    state: &AppState,
    method: &str,
    uri: &str,
    auth: &[(&str, String)],
    body: Value,
) -> (u16, Value, Option<String>) {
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
    let status = response.status().as_u16();
    let cookie = response
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    (status, body_json(response).await, cookie)
}

fn bearer(jwt: &str) -> [(&'static str, String); 1] {
    [("authorization", format!("Bearer {jwt}"))]
}

async fn login(state: &AppState, email: &str, password: &str) -> (u16, Value, Option<String>) {
    let body = json!({"email": email, "password": password});
    send(state, "POST", "/api/auth/login", &[], body).await
}

const EVENTS: [&str; 18] = [
    "access.denied",
    "auth.login",
    "auth.login_failed",
    "auth.logout",
    "auth.password_change",
    "auth.password_reset",
    "auth.refresh",
    "auth.refresh_reuse",
    "auth.register",
    "category.create",
    "category.update",
    "settings.update",
    "supplier.decision",
    "supplier.update",
    "tender_type.create",
    "tender_type.update",
    "user.create",
    "user.update",
];

/// Последняя запись журнала: действие, автор, объект, IP, подробности.
type Entry = (String, Option<i64>, Option<String>, Option<String>, Value);

async fn last(pool: &PgPool) -> Entry {
    sqlx::query_as(
        "SELECT action,actor_id,object_id,ip,details FROM audit_log ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Отпечаток всех изменяемых таблиц.
async fn snapshot(pool: &PgPool) -> Vec<String> {
    let mut rows = Vec::new();
    for table in ["users", "suppliers", "refresh_tokens", "login_attempts"] {
        let sql = match table {
            "users" => "SELECT t::text FROM users t ORDER BY id",
            "suppliers" => "SELECT t::text FROM suppliers t ORDER BY id",
            "refresh_tokens" => "SELECT t::text FROM refresh_tokens t ORDER BY id",
            _ => "SELECT t::text FROM login_attempts t ORDER BY id",
        };
        rows.extend(
            sqlx::query_scalar::<_, String>(sql)
                .fetch_all(pool)
                .await
                .unwrap(),
        );
    }
    rows
}

fn with_ip(auth: &[(&'static str, String)]) -> Vec<(&'static str, String)> {
    let mut headers = auth.to_vec();
    headers.push(("x-real-ip", "192.0.2.77".to_string()));
    headers
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_events_are_all_recorded_without_secrets(pool: PgPool) {
    // API работает под той же ролью, что и в Docker: прав должно хватать на каждый запрос.
    let state = test_state(crate::app_role::pool(&pool).await).await;
    let admin_id = insert_user(&pool, "events-admin@example.kz", "admin").await;
    let manager_id = insert_user(&pool, "events-manager@example.kz", "manager").await;
    let admin = with_ip(&bearer(&token(&state.jwt_secret, admin_id, "admin")));
    let manager = with_ip(&bearer(&token(&state.jwt_secret, manager_id, "manager")));
    let email = "events-supplier@example.kz";
    let mut secrets = vec!["Secret-One1!".to_string(), "Secret-Two2!".to_string()];
    let ip = || Some("192.0.2.77".to_string());

    let body = json!({"email": email, "password": "Secret-One1!", "full_name": "Поставщик"});
    let (status, response, _) =
        send(&state, "POST", "/api/auth/register", &with_ip(&[]), body).await;
    assert_eq!(status, 201);
    let user_id = response["id"].as_i64().unwrap();
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.register", Some(user_id), ip())
    );

    let body = json!({"email": email, "password": "Wrong-Pass9!"});
    secrets.push("Wrong-Pass9!".into());
    send(&state, "POST", "/api/auth/login", &with_ip(&[]), body).await;
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.login_failed", Some(user_id), ip())
    );

    let body = json!({"email": email, "password": "Secret-One1!"});
    let (_, session, cookie) = send(&state, "POST", "/api/auth/login", &with_ip(&[]), body).await;
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.login", Some(user_id), ip())
    );
    let jwt = session["access_token"].as_str().unwrap().to_string();
    let supplier = with_ip(&bearer(&jwt));
    let old_cookie = with_ip(&[("cookie", cookie.unwrap())]);
    secrets.push(jwt);
    secrets.push(old_cookie[0].1.replace("refresh_token=", ""));

    let (status, _, cookie) =
        send(&state, "POST", "/api/auth/refresh", &old_cookie, json!({})).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.refresh", Some(user_id), ip())
    );
    secrets.push(cookie.unwrap().replace("refresh_token=", ""));

    let (status, _, _) = send(&state, "POST", "/api/auth/refresh", &old_cookie, json!({})).await;
    assert_eq!(status, 401);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.refresh_reuse", Some(user_id), ip())
    );

    let body = json!({"name": "ТОО События", "bin": "770100000030"});
    let (status, _, _) = send(&state, "PUT", "/api/supplier/profile", &supplier, body).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("supplier.update", Some(user_id), ip())
    );
    assert_eq!(
        entry.4["status"],
        json!({"from": "incomplete", "to": "pending"})
    );
    let supplier_id = entry.2.unwrap();

    let uri = format!("/api/suppliers/{supplier_id}/decision");
    let body = json!({"status": "accredited", "reason": "Документы в порядке"});
    let (status, _, _) = send(&state, "POST", &uri, &manager, body).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("supplier.decision", Some(manager_id), ip())
    );
    assert_eq!(entry.2, Some(supplier_id));
    assert_eq!(
        entry.4["status"],
        json!({"from": "pending", "to": "accredited"})
    );
    assert_eq!(entry.4["reason"], "Документы в порядке");

    let (status, _, _) = send(&state, "GET", "/api/admin/users", &supplier, json!({})).await;
    assert_eq!(status, 403);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("access.denied", Some(user_id), ip())
    );
    assert_eq!(entry.2.as_deref(), Some("/api/admin/users"));
    assert_eq!(entry.4["method"], "GET");

    let body = json!({"current_password": "Secret-One1!", "password": "Secret-Two2!"});
    let (status, _, _) = send(&state, "POST", "/api/auth/password", &supplier, body).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.password_change", Some(user_id), ip())
    );

    let (status, _, _) = send(&state, "POST", "/api/auth/logout", &supplier, json!({})).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.logout", Some(user_id), ip())
    );

    let uri = format!("/api/admin/users/{user_id}/reset-password");
    let (_, response, _) = send(&state, "POST", &uri, &admin, json!({})).await;
    secrets.push(response["temporary_password"].as_str().unwrap().to_string());
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("auth.password_reset", Some(admin_id), ip())
    );

    let body = json!({
        "email": "events-expert@example.kz", "password": "Secret-New3!",
        "full_name": "Эксперт", "role": "expert"
    });
    secrets.push("Secret-New3!".into());
    let (status, created, _) = send(&state, "POST", "/api/admin/users", &admin, body).await;
    assert_eq!(status, 201);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("user.create", Some(admin_id), ip())
    );

    let uri = format!("/api/admin/users/{}", created["id"]);
    let (status, _, _) = send(&state, "PATCH", &uri, &admin, json!({"is_active": false})).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("user.update", Some(admin_id), ip())
    );

    let settings = json!({"description": "", "stages": [{
        "kind": "commercial", "days": 7,
        "criteria": [{"title": "Цена", "weight": 100, "is_price": true}],
    }]});
    let body = json!({"title": "Товары", "settings": settings});
    let (status, created, _) = send(&state, "POST", "/api/admin/tender-types", &admin, body).await;
    assert_eq!(status, 201);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("tender_type.create", Some(admin_id), ip())
    );

    let uri = format!("/api/admin/tender-types/{}", created["id"]);
    let body = json!({
        "title": "Товары", "is_active": false, "version": 1, "settings": settings
    });
    let (status, _, _) = send(&state, "PUT", &uri, &admin, body).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("tender_type.update", Some(admin_id), ip())
    );

    let body = json!({
        "min_days": 8, "extension_days": 3, "min_participants": 2, "max_file_mb": 20, "version": 1
    });
    let (status, _, _) = send(&state, "PUT", "/api/admin/settings", &admin, body).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("settings.update", Some(admin_id), ip())
    );

    let uri = "/api/admin/categories";
    let (status, created, _) = send(&state, "POST", uri, &admin, json!({"title": "Мебель"})).await;
    assert_eq!(status, 201);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("category.create", Some(admin_id), ip())
    );
    let uri = format!("{uri}/{}", created["id"]);
    let (status, _, _) = send(&state, "PATCH", &uri, &admin, json!({"is_active": false})).await;
    assert_eq!(status, 200);
    let entry = last(&pool).await;
    assert_eq!(
        (entry.0.as_str(), entry.1, entry.3),
        ("category.update", Some(admin_id), ip())
    );

    // Все события плана, и только они, по одному разу.
    let mut actions: Vec<String> = sqlx::query_scalar("SELECT action FROM audit_log")
        .fetch_all(&pool)
        .await
        .unwrap();
    actions.sort();
    assert_eq!(actions, EVENTS);

    secrets.extend(
        sqlx::query_scalar::<_, String>(
            "SELECT password_hash FROM users WHERE password_hash <> 'not-used' \
             UNION ALL SELECT token_hash FROM refresh_tokens",
        )
        .fetch_all(&pool)
        .await
        .unwrap(),
    );
    let log = sqlx::query_scalar::<_, String>("SELECT a::text FROM audit_log a")
        .fetch_all(&pool)
        .await
        .unwrap()
        .join("\n");
    for secret in secrets {
        assert!(!log.contains(&secret), "secret leaked into audit_log");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_events_failure_rolls_back_every_change(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let password = "Rollback-1!";
    let user = insert_user(&pool, "rollback-supplier@example.kz", "supplier").await;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2")
        .bind(app::auth::hash_password(password).unwrap())
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let supplier_id: i64 = sqlx::query_scalar(
        "INSERT INTO suppliers (user_id,name,bin,status) \
         VALUES ($1,'ТОО Откат','770100000031','pending') RETURNING id",
    )
    .bind(user)
    .fetch_one(&pool)
    .await
    .unwrap();
    let admin_id = insert_user(&pool, "rollback-admin@example.kz", "admin").await;
    let manager_id = insert_user(&pool, "rollback-manager@example.kz", "manager").await;
    let admin = bearer(&token(&state.jwt_secret, admin_id, "admin")).to_vec();
    let manager = bearer(&token(&state.jwt_secret, manager_id, "manager")).to_vec();

    let email = "rollback-supplier@example.kz";
    let (_, session, used) = login(&state, email, password).await;
    let used = vec![("cookie", used.unwrap())];
    let supplier = bearer(session["access_token"].as_str().unwrap()).to_vec();
    let (_, _, live) = send(&state, "POST", "/api/auth/refresh", &used, json!({})).await;
    let live = vec![("cookie", live.unwrap())];

    // С этого момента журнал не принимает ни одной записи.
    sqlx::query("ALTER TABLE audit_log ADD CONSTRAINT broken CHECK (false) NOT VALID")
        .execute(&pool)
        .await
        .unwrap();
    let before = snapshot(&pool).await;
    let none = Vec::new();

    let decision = format!("/api/suppliers/{supplier_id}/decision");
    let user_uri = format!("/api/admin/users/{user}");
    let reset = format!("/api/admin/users/{user}/reset-password");
    let new_user = json!({
        "email": "rollback-new@example.kz", "password": password,
        "full_name": "Новый", "role": "expert"
    });
    for (method, uri, auth, body) in [
        ("POST", "/api/auth/register", &none, new_user.clone()),
        (
            "POST",
            "/api/auth/login",
            &none,
            json!({"email": email, "password": password}),
        ),
        (
            "POST",
            "/api/auth/login",
            &none,
            json!({"email": email, "password": "Wrong-1234!"}),
        ),
        (
            "POST",
            "/api/auth/login",
            &none,
            json!({"email": "nobody@example.kz", "password": "x"}),
        ),
        ("POST", "/api/auth/refresh", &live, json!({})),
        ("POST", "/api/auth/refresh", &used, json!({})),
        ("POST", "/api/auth/logout", &supplier, json!({})),
        (
            "POST",
            "/api/auth/password",
            &supplier,
            json!({"current_password": password, "password": "Rollback-2!"}),
        ),
        (
            "PUT",
            "/api/supplier/profile",
            &supplier,
            json!({"name": "ТОО Другое", "bin": "770100000032"}),
        ),
        (
            "POST",
            decision.as_str(),
            &manager,
            json!({"status": "accredited", "reason": "Да"}),
        ),
        ("POST", "/api/admin/users", &admin, new_user.clone()),
        (
            "PATCH",
            user_uri.as_str(),
            &admin,
            json!({"is_active": false}),
        ),
        ("POST", reset.as_str(), &admin, json!({})),
    ] {
        let (status, response, cookie) = send(&state, method, uri, auth, body.clone()).await;
        assert_eq!(status, 500, "{method} {uri} {body}: {response}");
        assert!(cookie.is_none(), "{method} {uri}");
        assert_eq!(snapshot(&pool).await, before, "{method} {uri} {body}");
    }

    // Отказ в доступе остаётся отказом.
    let (status, _, _) = send(&state, "GET", "/api/admin/users", &supplier, json!({})).await;
    assert_eq!(status, 403);
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_events_revoked_token_is_not_reported_as_reuse(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let user = insert_user(&pool, "revoked@example.kz", "manager").await;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2")
        .bind(app::auth::hash_password("Revoked-1!").unwrap())
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let (_, session, cookie) = login(&state, "revoked@example.kz", "Revoked-1!").await;
    let auth = bearer(session["access_token"].as_str().unwrap());
    send(&state, "POST", "/api/auth/logout", &auth, json!({})).await;

    let cookie = [("cookie", cookie.unwrap())];
    let (status, _, _) = send(&state, "POST", "/api/auth/refresh", &cookie, json!({})).await;
    assert_eq!(status, 401);
    assert_eq!(last(&pool).await.0, "auth.logout");
}
