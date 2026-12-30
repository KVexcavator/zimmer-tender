use sqlx::{PgPool, postgres::PgPoolOptions};

/// Пул к той же тестовой базе под ролью `zimmer_app`, как у API в Docker.
pub async fn pool(owner: &PgPool) -> PgPool {
    let options = owner
        .connect_options()
        .as_ref()
        .clone()
        .options([("role", "zimmer_app")]);
    PgPoolOptions::new()
        .max_connections(3)
        .connect_with(options)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn app_role_seeds_but_cannot_weaken_audit_log(pool_owner: PgPool) {
    let app = pool(&pool_owner).await;
    let role: String = sqlx::query_scalar("SELECT current_user::text")
        .fetch_one(&app)
        .await
        .unwrap();
    assert_eq!(role, "zimmer_app");
    app::seed::run(&app).await.unwrap();

    for sql in [
        "ALTER TABLE audit_log DISABLE TRIGGER ALL",
        "DROP TRIGGER audit_log_no_delete ON audit_log",
        "DROP TABLE audit_log",
        "DELETE FROM audit_log",
        "CREATE TABLE intruder (id int)",
    ] {
        let error = sqlx::query(sql).execute(&app).await.unwrap_err();
        // 42501: недостаточно прав.
        let code = error.as_database_error().unwrap().code().unwrap();
        assert_eq!(code, "42501", "{sql}: {error}");
    }
}
