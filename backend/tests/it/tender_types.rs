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
        jwt_secret: "tender_types_test_secret_minimum_32".to_string(),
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

const URI: &str = "/api/admin/tender-types";

/// Тип «Товары» от имени администратора: заголовки, адрес типа.
async fn setup(pool: &PgPool, state: &AppState) -> (Vec<(&'static str, String)>, String) {
    let admin_id = insert_user(pool, "types-admin@example.kz", "admin").await;
    let admin = bearer(&token(&state.jwt_secret, admin_id, "admin")).to_vec();
    let body = json!({"title": " Товары ", "settings": {"description": " Поставка "}});
    let (status, created) = send(state, "POST", URI, &admin, body).await;
    assert_eq!(status, 201, "{created}");
    assert_eq!(created["title"], "Товары");
    assert_eq!(created["is_active"], true);
    assert_eq!(created["version"], 1);
    assert_eq!(
        created["settings"],
        json!({"description": "Поставка", "fields": []})
    );
    (admin, format!("{URI}/{}", created["id"]))
}

fn edit(title: &str, is_active: bool, version: i64, description: &str) -> Value {
    json!({
        "title": title, "is_active": is_active, "version": version,
        "settings": {"description": description},
    })
}

async fn versions(pool: &PgPool) -> Vec<(i32, Value)> {
    sqlx::query_as("SELECT version, settings FROM tender_type_versions ORDER BY version")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn tender_types_every_save_adds_version_and_keeps_old(pool: PgPool) {
    // Под ролью приложения, как в Docker.
    let app = crate::app_role::pool(&pool).await;
    let state = test_state(app.clone()).await;
    let (admin, uri) = setup(&pool, &state).await;

    let (status, body) = send(
        &state,
        "PUT",
        &uri,
        &admin,
        edit("Товары", true, 1, "Другое"),
    )
    .await;
    assert_eq!((status, &body["version"]), (200, &json!(2)), "{body}");
    let (status, body) = send(
        &state,
        "PUT",
        &uri,
        &admin,
        edit("Закупка товаров", false, 2, "Другое"),
    )
    .await;
    assert_eq!((status, &body["version"]), (200, &json!(3)), "{body}");
    assert_eq!(
        versions(&pool).await,
        [
            (1, json!({"description": "Поставка", "fields": []})),
            (2, json!({"description": "Другое", "fields": []})),
            (3, json!({"description": "Другое", "fields": []})),
        ]
    );

    // Отключённый тип остаётся в списке.
    let (_, list) = send(&state, "GET", URI, &admin, json!({})).await;
    assert_eq!(list, json!([body]));
    assert_eq!(body["is_active"], false);

    // Без изменений новой версии нет.
    let (status, body) = send(
        &state,
        "PUT",
        &uri,
        &admin,
        edit(" Закупка товаров ", false, 3, "Другое"),
    )
    .await;
    assert_eq!((status, &body["code"]), (400, &json!("NO_CHANGES")));
    assert_eq!(versions(&pool).await.len(), 3);

    for sql in [
        "UPDATE tender_type_versions SET settings = '{}'",
        "DELETE FROM tender_type_versions",
        "DELETE FROM tender_types",
    ] {
        let error = sqlx::query(sql).execute(&app).await.unwrap_err();
        // 42501: недостаточно прав.
        let code = error.as_database_error().unwrap().code().unwrap();
        assert_eq!(code, "42501", "{sql}");
    }

    let details: Vec<Value> = sqlx::query_scalar(
        "SELECT details FROM audit_log WHERE object_type = 'tender_type' ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(details[0], json!({"title": "Товары", "version": 1}));
    assert_eq!(details[1]["settings_changed"], true);
    assert_eq!(
        details[2],
        json!({
            "title": {"from": "Товары", "to": "Закупка товаров"},
            "is_active": {"from": true, "to": false},
            "version": {"from": 2, "to": 3},
            "settings_changed": false,
        })
    );
    assert_eq!(details.len(), 3);

    let (_, log) = send(
        &state,
        "GET",
        "/api/admin/audit?object_type=tender_type&action=tender_type.create",
        &admin,
        json!({}),
    )
    .await;
    assert_eq!(log["items"][0]["object_name"], "Закупка товаров");
}

#[sqlx::test(migrations = "./migrations")]
async fn tender_types_concurrent_edit_is_rejected(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (admin, uri) = setup(&pool, &state).await;

    let (first, second) = tokio::join!(
        send(
            &state,
            "PUT",
            &uri,
            &admin,
            edit("Товары", true, 1, "Первый")
        ),
        send(
            &state,
            "PUT",
            &uri,
            &admin,
            edit("Товары", true, 1, "Второй")
        ),
    );
    let mut statuses = [first.0, second.0];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409]);
    let rejected = if first.0 == 409 { first.1 } else { second.1 };
    assert_eq!(rejected["code"], "TENDER_TYPE_CHANGED");
    assert_eq!(versions(&pool).await.len(), 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn tender_types_errors(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (admin, uri) = setup(&pool, &state).await;
    let body = json!({"title": "Услуги", "settings": {"description": ""}});
    assert_eq!(send(&state, "POST", URI, &admin, body).await.0, 201);

    let settings = json!({"description": ""});
    let missing = format!("{URI}/999999");
    let cases = [
        (
            "POST",
            URI,
            json!({"title": " ", "settings": settings}),
            400,
            "VALIDATION_ERROR",
            "REQUIRED",
        ),
        (
            "POST",
            URI,
            json!({"title": "товары", "settings": settings}),
            409,
            "TENDER_TYPE_TITLE_TAKEN",
            "TAKEN",
        ),
        (
            "PUT",
            uri.as_str(),
            edit("УСЛУГИ", true, 1, ""),
            409,
            "TENDER_TYPE_TITLE_TAKEN",
            "TAKEN",
        ),
        (
            "PUT",
            uri.as_str(),
            edit("", true, 1, ""),
            400,
            "VALIDATION_ERROR",
            "REQUIRED",
        ),
        (
            "PUT",
            missing.as_str(),
            edit("Работы", true, 1, ""),
            404,
            "TENDER_TYPE_NOT_FOUND",
            "",
        ),
        (
            "POST",
            URI,
            json!({"title": "Работы"}),
            400,
            "BAD_REQUEST",
            "",
        ),
        (
            "POST",
            URI,
            json!({"title": "Работы", "settings": {"description": "", "x": 1}}),
            400,
            "BAD_REQUEST",
            "",
        ),
        (
            "POST",
            URI,
            json!({"title": "Работы", "settings": settings, "x": 1}),
            400,
            "BAD_REQUEST",
            "",
        ),
    ];
    for (method, uri, body, status, code, field) in cases {
        let name = body.to_string();
        let (got, response) = send(&state, method, uri, &admin, body).await;
        assert_eq!((got, &response["code"]), (status, &json!(code)), "{name}");
        let expected = if field.is_empty() {
            Value::Null
        } else {
            json!(field)
        };
        assert_eq!(response["fields"]["title"]["code"], expected, "{name}");
    }
    assert_eq!(versions(&pool).await.len(), 2);
}

/// Журнал не записан: тип не сохранён.
#[sqlx::test(migrations = "./migrations")]
async fn tender_types_audit_failure_rolls_back(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (admin, uri) = setup(&pool, &state).await;
    sqlx::query(
        "ALTER TABLE audit_log ADD CONSTRAINT reject CHECK (object_type <> 'tender_type') NOT VALID",
    )
    .execute(&pool)
    .await
    .unwrap();

    let body = json!({"title": "Услуги", "settings": {"description": ""}});
    assert_eq!(send(&state, "POST", URI, &admin, body).await.0, 500);
    let body = edit("Другое", false, 1, "Другое");
    assert_eq!(send(&state, "PUT", &uri, &admin, body).await.0, 500);

    let (_, list) = send(&state, "GET", URI, &admin, json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["title"], "Товары");
    assert_eq!(list[0]["version"], 1);
    assert_eq!(versions(&pool).await.len(), 1);
}

fn field(key: &str, kind: &str, filled_by: &str, visible_to: &str, options: Value) -> Value {
    json!({
        "key": key, "title": " Поле ", "kind": kind, "required": true,
        "filled_by": filled_by, "visible_to": visible_to, "options": options,
    })
}

#[sqlx::test(migrations = "./migrations")]
async fn tender_types_fields_are_saved_in_order(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (admin, uri) = setup(&pool, &state).await;
    let fields = json!([
        field("place", "string", "manager", "everyone", json!([])),
        field("notes", "text", "manager", "participants", json!([])),
        field("count", "integer", "manager", "staff", json!([])),
        field("budget", "amount", "manager", "staff", json!([])),
        field("start", "date", "manager", "everyone", json!([])),
        field("vat", "boolean", "manager", "everyone", json!([])),
        field(
            "terms",
            "choice",
            "supplier",
            "staff",
            json!([" Опт ", "Розница"])
        ),
    ]);
    let mut body = edit("Товары", true, 1, "");
    body["settings"]["fields"] = fields.clone();
    let (status, saved) = send(&state, "PUT", &uri, &admin, body).await;
    assert_eq!(status, 200, "{saved}");

    let mut expected = fields;
    for spec in expected.as_array_mut().unwrap() {
        spec["title"] = json!("Поле");
    }
    expected[6]["options"] = json!(["Опт", "Розница"]);
    let (_, list) = send(&state, "GET", URI, &admin, json!({})).await;
    assert_eq!(list[0]["settings"]["fields"], expected);

    // Первая версия сохранена до появления полей и читается по-прежнему.
    sqlx::query("UPDATE tender_type_versions SET settings = settings - 'fields' WHERE version = 2")
        .execute(&pool)
        .await
        .unwrap();
    let (status, list) = send(&state, "GET", URI, &admin, json!({})).await;
    assert_eq!((status, &list[0]["settings"]["fields"]), (200, &json!([])));
}

#[sqlx::test(migrations = "./migrations")]
async fn tender_types_field_errors_name_exact_place(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (admin, uri) = setup(&pool, &state).await;
    let good = field("ok", "string", "manager", "everyone", json!([]));
    let mut untitled = field("a", "string", "manager", "staff", json!([]));
    untitled["title"] = json!(" ");
    let long = "a".repeat(41);
    let cases = [
        (untitled, "title", "REQUIRED"),
        (
            field("Ключ", "string", "manager", "staff", json!([])),
            "key",
            "KEY_FORMAT",
        ),
        (
            field("", "string", "manager", "staff", json!([])),
            "key",
            "KEY_FORMAT",
        ),
        (
            field(&long, "string", "manager", "staff", json!([])),
            "key",
            "KEY_FORMAT",
        ),
        (
            field("ok", "string", "manager", "staff", json!([])),
            "key",
            "DUPLICATE",
        ),
        (
            field("a", "string", "supplier", "everyone", json!([])),
            "visible_to",
            "STAFF_ONLY",
        ),
        (
            field("a", "string", "supplier", "participants", json!([])),
            "visible_to",
            "STAFF_ONLY",
        ),
        (
            field("a", "choice", "manager", "staff", json!(["Одно"])),
            "options",
            "TWO_OPTIONS",
        ),
        (
            field("a", "string", "manager", "staff", json!(["Б", "В"])),
            "options",
            "NOT_ALLOWED",
        ),
        (
            field("a", "choice", "manager", "staff", json!(["Б", " Б "])),
            "options.1",
            "DUPLICATE",
        ),
        (
            field("a", "choice", "manager", "staff", json!(["Б", ""])),
            "options.1",
            "REQUIRED",
        ),
    ];
    for (bad, place, code) in cases {
        let name = bad.to_string();
        let mut body = edit("Товары", true, 1, "");
        body["settings"]["fields"] = json!([good, bad]);
        let (status, response) = send(&state, "PUT", &uri, &admin, body).await;
        assert_eq!(
            (status, &response["code"]),
            (400, &json!("VALIDATION_ERROR")),
            "{name}"
        );
        let path = format!("settings.fields.1.{place}");
        assert_eq!(response["fields"], json!({path: {"code": code}}), "{name}");
    }

    // Неизвестный вид и лишний ключ это ошибка запроса, а не формы.
    let mut extra = good.clone();
    extra["x"] = json!(1);
    for bad in [field("a", "file", "manager", "staff", json!([])), extra] {
        let mut body = edit("Товары", true, 1, "");
        body["settings"]["fields"] = json!([bad]);
        let (status, response) = send(&state, "PUT", &uri, &admin, body).await;
        assert_eq!((status, &response["code"]), (400, &json!("BAD_REQUEST")));
    }
    assert_eq!(versions(&pool).await.len(), 1);
}
