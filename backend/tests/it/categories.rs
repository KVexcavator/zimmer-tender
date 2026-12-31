use serde_json::{Value, json};
use sqlx::PgPool;

use crate::tender_types::{bearer, insert_user, send, test_state, token};

const URI: &str = "/api/admin/categories";
type Auth = [(&'static str, String); 1];

/// Администратор и категория «Мебель».
async fn setup(pool: &PgPool, state: &app::AppState) -> (i64, Auth, String) {
    let id = insert_user(pool, "categories-admin@example.kz", "admin").await;
    let auth = bearer(&token(&state.jwt_secret, id, "admin"));
    let (status, created) = send(state, "POST", URI, &auth, json!({"title": " Мебель "})).await;
    assert_eq!(status, 201, "{created}");
    assert_eq!(created["title"], "Мебель");
    assert_eq!(created["is_active"], true);
    (id, auth, format!("{URI}/{}", created["id"]))
}

async fn titles(state: &app::AppState, auth: &Auth) -> Vec<(String, bool)> {
    let (status, list) = send(state, "GET", URI, auth, json!({})).await;
    assert_eq!(status, 200);
    let pair = |c: &Value| {
        (
            c["title"].as_str().unwrap().to_string(),
            c["is_active"].as_bool().unwrap(),
        )
    };
    list.as_array().unwrap().iter().map(pair).collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn categories_changes_are_saved_and_logged(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (admin, auth, uri) = setup(&pool, &state).await;
    let (status, _) = send(&state, "POST", URI, &auth, json!({"title": "бумага"})).await;
    assert_eq!(status, 201);

    // Меняется только переданное поле.
    let (status, saved) = send(&state, "PATCH", &uri, &auth, json!({"is_active": false})).await;
    assert_eq!((status, &saved["title"]), (200, &json!("Мебель")));
    let body = json!({"title": " Офисная мебель "});
    let (status, saved) = send(&state, "PATCH", &uri, &auth, body).await;
    assert_eq!((status, &saved["is_active"]), (200, &json!(false)));
    // Сменить только регистр букв можно: название занято самой этой категорией.
    let body = json!({"title": "Офисная Мебель", "is_active": true});
    assert_eq!(send(&state, "PATCH", &uri, &auth, body).await.0, 200);
    let expected = [
        ("бумага".to_string(), true),
        ("Офисная Мебель".to_string(), true),
    ];
    assert_eq!(titles(&state, &auth).await, expected);

    let log: Vec<(Option<i64>, String, Value)> = sqlx::query_as(
        "SELECT actor_id, action, details FROM audit_log \
         WHERE object_type = 'category' ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let event = |action: &str, details: Value| (Some(admin), format!("category.{action}"), details);
    assert_eq!(
        log,
        [
            event("create", json!({"title": "Мебель"})),
            event("create", json!({"title": "бумага"})),
            event(
                "update",
                json!({"title": {"from": "Мебель", "to": "Мебель"},
                       "is_active": {"from": true, "to": false}}),
            ),
            event(
                "update",
                json!({"title": {"from": "Мебель", "to": "Офисная мебель"},
                       "is_active": {"from": false, "to": false}}),
            ),
            event(
                "update",
                json!({"title": {"from": "Офисная мебель", "to": "Офисная Мебель"},
                       "is_active": {"from": false, "to": true}}),
            ),
        ]
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn categories_errors(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (_, auth, uri) = setup(&pool, &state).await;
    let (_, other) = send(&state, "POST", URI, &auth, json!({"title": "Бумага"})).await;
    let other = format!("{URI}/{}", other["id"]);
    let missing = format!("{URI}/999");

    for (method, uri, body, status, code, field) in [
        (
            "POST",
            URI,
            json!({"title": "  "}),
            400,
            "VALIDATION_ERROR",
            "REQUIRED",
        ),
        (
            "PATCH",
            &uri,
            json!({"title": ""}),
            400,
            "VALIDATION_ERROR",
            "REQUIRED",
        ),
        (
            "POST",
            URI,
            json!({"title": "МЕБЕЛЬ"}),
            409,
            "CATEGORY_TITLE_TAKEN",
            "TAKEN",
        ),
        (
            "PATCH",
            &other,
            json!({"title": "мебель"}),
            409,
            "CATEGORY_TITLE_TAKEN",
            "TAKEN",
        ),
        ("PATCH", &uri, json!({}), 400, "NO_CHANGES", ""),
        (
            "PATCH",
            &uri,
            json!({"title": " Мебель ", "is_active": true}),
            400,
            "NO_CHANGES",
            "",
        ),
        (
            "PATCH",
            &missing,
            json!({"title": "Стол"}),
            404,
            "CATEGORY_NOT_FOUND",
            "",
        ),
        (
            "POST",
            URI,
            json!({"title": "Стол", "parent": 1}),
            400,
            "BAD_REQUEST",
            "",
        ),
    ] {
        let (actual, error) = send(&state, method, uri, &auth, body.clone()).await;
        assert_eq!((actual, &error["code"]), (status, &json!(code)), "{body}");
        let expected = if field.is_empty() {
            Value::Null
        } else {
            json!(field)
        };
        assert_eq!(error["fields"]["title"]["code"], expected, "{body}");
    }
    let expected = [("Бумага".to_string(), true), ("Мебель".to_string(), true)];
    assert_eq!(titles(&state, &auth).await, expected);
}

/// Журнал не записан: категория не сохранена.
#[sqlx::test(migrations = "./migrations")]
async fn categories_audit_failure_rolls_back(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (_, auth, uri) = setup(&pool, &state).await;
    sqlx::query(
        "ALTER TABLE audit_log ADD CONSTRAINT reject CHECK (object_type <> 'category') NOT VALID",
    )
    .execute(&pool)
    .await
    .unwrap();
    let body = json!({"title": "Стол"});
    assert_eq!(send(&state, "POST", URI, &auth, body.clone()).await.0, 500);
    assert_eq!(send(&state, "PATCH", &uri, &auth, body).await.0, 500);
    assert_eq!(titles(&state, &auth).await, [("Мебель".to_string(), true)]);
}

/// Приложению хватает его прав в базе, а удалить категорию оно не может.
#[sqlx::test(migrations = "./migrations")]
async fn categories_app_role_cannot_delete(pool: PgPool) {
    let app = crate::app_role::pool(&pool).await;
    let state = test_state(app.clone()).await;
    let (_, auth, uri) = setup(&pool, &state).await;
    let (status, _) = send(&state, "PATCH", &uri, &auth, json!({"title": "Стол"})).await;
    assert_eq!(status, 200);
    let error = sqlx::query("DELETE FROM categories").execute(&app).await;
    let error = error.unwrap_err();
    let code = error.as_database_error().unwrap().code().unwrap();
    assert_eq!(code, "42501", "{error}");
}
