use serde_json::json;
use sqlx::PgPool;

use crate::tender_types::{bearer, send, test_state, token};

async fn rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT u::text FROM users u UNION ALL SELECT s::text FROM suppliers s \
         UNION ALL SELECT t::text FROM tender_types t \
         UNION ALL SELECT v::text FROM tender_type_versions v \
         UNION ALL SELECT c::text FROM categories c ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn seed_twice_changes_nothing(pool: PgPool) {
    app::seed::run(&pool).await.unwrap();
    let first = rows(&pool).await;
    assert_eq!(
        first.len(),
        8 + 4 + 2 + 2 + 6,
        "пользователи, профили поставщиков, типы, их версии, категории"
    );

    app::seed::run(&pool).await.unwrap();
    assert_eq!(rows(&pool).await, first);
}

/// Администратор переименовал, поправил и отключил готовое: повторный запуск ничего не вернул.
#[sqlx::test(migrations = "./migrations")]
async fn seed_keeps_admin_changes(pool: PgPool) {
    app::seed::run(&pool).await.unwrap();
    let state = test_state(pool.clone()).await;
    let admin: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = 'admin@example.kz'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let auth = bearer(&token(&state.jwt_secret, admin, "admin"));

    let (_, types) = send(&state, "GET", "/api/admin/tender-types", &auth, json!({})).await;
    for (kind, name) in types
        .as_array()
        .unwrap()
        .iter()
        .zip(["Закупка товаров", "Услуги"])
    {
        let mut settings = kind["settings"].clone();
        settings["description"] = json!("Правка администратора");
        let body = json!({"title": name, "is_active": false, "version": 1, "settings": settings});
        let uri = format!("/api/admin/tender-types/{}", kind["id"]);
        assert_eq!(send(&state, "PUT", &uri, &auth, body).await.0, 200);
    }
    let (_, categories) = send(&state, "GET", "/api/admin/categories", &auth, json!({})).await;
    let uri = format!("/api/admin/categories/{}", categories[0]["id"]);
    let body = json!({"title": "Бумага", "is_active": false});
    assert_eq!(send(&state, "PATCH", &uri, &auth, body).await.0, 200);

    let before = rows(&pool).await;
    app::seed::run(&pool).await.unwrap();
    assert_eq!(rows(&pool).await, before);
}
