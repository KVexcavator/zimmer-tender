use sqlx::PgPool;

async fn rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT u::text FROM users u UNION ALL SELECT s::text FROM suppliers s ORDER BY 1",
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
        8 + 4,
        "8 пользователей и 4 профиля поставщиков"
    );

    app::seed::run(&pool).await.unwrap();
    assert_eq!(rows(&pool).await, first);
}
