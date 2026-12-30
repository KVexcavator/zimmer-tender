use sqlx::{PgPool, postgres::PgConnection};

async fn set_role(conn: &mut PgConnection, role: &str) {
    match role {
        "zimmer_owner" => sqlx::query("SET ROLE zimmer_owner")
            .execute(conn)
            .await
            .expect("test role must be granted zimmer_owner"),
        "zimmer_app" => sqlx::query("SET ROLE zimmer_app")
            .execute(conn)
            .await
            .expect("test role must be granted zimmer_app"),
        _ => panic!("unsupported test role: {role}"),
    };
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_guard_rejects_negative_tiyn(pool: PgPool) {
    sqlx::query("CREATE TEMP TABLE tiyn_probe(value tiyn)")
        .execute(&pool)
        .await
        .unwrap();
    let result = sqlx::query("INSERT INTO tiyn_probe(value) VALUES (-1::tiyn)")
        .execute(&pool)
        .await;
    assert!(result.is_err(), "negative tiyn insertion must be rejected");
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_guard_owner_mutations_fail(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    set_role(&mut conn, "zimmer_owner").await;

    let update = sqlx::query("UPDATE audit_log SET action = 'changed'")
        .execute(&mut *conn)
        .await;
    assert!(update.is_err(), "owner UPDATE must fail");

    let delete = sqlx::query("DELETE FROM audit_log")
        .execute(&mut *conn)
        .await;
    assert!(delete.is_err(), "owner DELETE must fail");

    let truncate = sqlx::query("TRUNCATE audit_log").execute(&mut *conn).await;
    assert!(truncate.is_err(), "owner TRUNCATE must fail");
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_guard_app_mutations_fail_and_insert_passes(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    set_role(&mut conn, "zimmer_app").await;

    let update = sqlx::query("UPDATE audit_log SET action = 'changed'")
        .execute(&mut *conn)
        .await;
    assert!(update.is_err(), "app UPDATE must fail");

    let delete = sqlx::query("DELETE FROM audit_log")
        .execute(&mut *conn)
        .await;
    assert!(delete.is_err(), "app DELETE must fail");

    let truncate = sqlx::query("TRUNCATE audit_log").execute(&mut *conn).await;
    assert!(truncate.is_err(), "app TRUNCATE must fail");

    let insert = sqlx::query(
        "INSERT INTO audit_log (action, object_type, object_id, ip, details) \
         VALUES ('test.insert', 'test', '1', '127.0.0.1', '{}'::jsonb)",
    )
    .execute(&mut *conn)
    .await;
    assert!(insert.is_ok(), "app INSERT must pass: {insert:?}");
}
