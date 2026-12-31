use serde_json::{Value, json};
use sqlx::PgPool;

use crate::tender_types::{bearer, insert_user, send, test_state, token};

const URI: &str = "/api/admin/settings";
type Auth = [(&'static str, String); 1];

fn body(days: i32, extension: i32, participants: i32, file: i32, version: i32) -> Value {
    json!({
        "min_days": days, "extension_days": extension,
        "min_participants": participants, "max_file_mb": file, "version": version,
    })
}

async fn admin(pool: &PgPool, state: &app::AppState) -> (i64, Auth) {
    let id = insert_user(pool, "settings-admin@example.kz", "admin").await;
    (id, bearer(&token(&state.jwt_secret, id, "admin")))
}

async fn events(pool: &PgPool) -> Vec<(Option<i64>, Value)> {
    sqlx::query_as("SELECT actor_id, details FROM audit_log WHERE action = 'settings.update'")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn settings_change_is_saved_and_logged(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (id, auth) = admin(&pool, &state).await;
    let (status, initial) = send(&state, "GET", URI, &auth, json!({})).await;
    assert_eq!((status, initial), (200, body(7, 3, 2, 20, 1)));

    let (status, saved) = send(&state, "PUT", URI, &auth, body(10, 3, 2, 50, 1)).await;
    assert_eq!((status, saved), (200, body(10, 3, 2, 50, 2)));
    let (_, current) = send(&state, "GET", URI, &auth, json!({})).await;
    assert_eq!(current, body(10, 3, 2, 50, 2));
    let details = json!({
        "min_days": {"from": 7, "to": 10},
        "extension_days": {"from": 3, "to": 3},
        "min_participants": {"from": 2, "to": 2},
        "max_file_mb": {"from": 20, "to": 50},
    });
    assert_eq!(events(&pool).await, [(Some(id), details)]);

    // Сохранение без правок и по устаревшему номеру ничего не меняет.
    let (status, error) = send(&state, "PUT", URI, &auth, body(10, 3, 2, 50, 2)).await;
    assert_eq!((status, &error["code"]), (400, &json!("NO_CHANGES")));
    let (status, error) = send(&state, "PUT", URI, &auth, body(5, 5, 5, 5, 1)).await;
    assert_eq!((status, &error["code"]), (409, &json!("SETTINGS_CHANGED")));
    let (_, current) = send(&state, "GET", URI, &auth, json!({})).await;
    assert_eq!(current, body(10, 3, 2, 50, 2));
    assert_eq!(events(&pool).await.len(), 1);
}

/// Крайние значения приняты, соседние с ними отклоняют и сервер, и база.
#[sqlx::test(migrations = "./migrations")]
async fn settings_bounds(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (_, auth) = admin(&pool, &state).await;
    let (status, _) = send(&state, "PUT", URI, &auth, body(365, 30, 20, 100, 1)).await;
    assert_eq!(status, 200);
    let (status, _) = send(&state, "PUT", URI, &auth, body(1, 1, 1, 1, 2)).await;
    assert_eq!(status, 200);

    let limits = [
        ("min_days", "DAYS_RANGE", 365),
        ("extension_days", "EXTENSION_RANGE", 30),
        ("min_participants", "PARTICIPANTS_RANGE", 20),
        ("max_file_mb", "FILE_SIZE_RANGE", 100),
    ];
    for wrong in [body(0, 0, 0, 0, 3), body(366, 31, 21, 101, 3)] {
        let (status, error) = send(&state, "PUT", URI, &auth, wrong.clone()).await;
        assert_eq!((status, &error["code"]), (400, &json!("VALIDATION_ERROR")));
        for (field, code, max) in limits {
            let expected = json!({"code": code, "params": {"min": 1, "max": max}});
            assert_eq!(error["fields"][field], expected);

            let sql = format!("UPDATE platform_settings SET {field} = {}", wrong[field]);
            let error = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&pool).await;
            let error = error.unwrap_err();
            assert!(
                error.as_database_error().unwrap().is_check_violation(),
                "{field}"
            );
        }
    }
    for wrong in [json!({}), json!({"min_days": "7"})] {
        let (status, error) = send(&state, "PUT", URI, &auth, wrong).await;
        assert_eq!((status, &error["code"]), (400, &json!("BAD_REQUEST")));
    }
    assert_eq!(events(&pool).await.len(), 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn settings_audit_failure_rolls_back(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let (_, auth) = admin(&pool, &state).await;
    sqlx::query(
        "ALTER TABLE audit_log ADD CONSTRAINT reject CHECK (object_type <> 'settings') NOT VALID",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (status, _) = send(&state, "PUT", URI, &auth, body(10, 3, 2, 50, 1)).await;
    assert_eq!(status, 500);
    let (_, current) = send(&state, "GET", URI, &auth, json!({})).await;
    assert_eq!(current, body(7, 3, 2, 20, 1));
}

/// Строка всегда одна: приложение не добавит вторую и не удалит первую.
#[sqlx::test(migrations = "./migrations")]
async fn settings_app_role_can_only_change_the_row(pool: PgPool) {
    let app = crate::app_role::pool(&pool).await;
    for sql in [
        "INSERT INTO platform_settings DEFAULT VALUES",
        "DELETE FROM platform_settings",
    ] {
        let error = sqlx::query(sql).execute(&app).await.unwrap_err();
        let code = error.as_database_error().unwrap().code().unwrap();
        assert_eq!(code, "42501", "{sql}: {error}");
    }
    let second = sqlx::query("INSERT INTO platform_settings DEFAULT VALUES")
        .execute(&pool)
        .await;
    assert!(
        second
            .unwrap_err()
            .as_database_error()
            .unwrap()
            .is_unique_violation()
    );

    let state = test_state(app).await;
    let (_, auth) = admin(&pool, &state).await;
    let (status, _) = send(&state, "PUT", URI, &auth, body(8, 3, 2, 20, 1)).await;
    assert_eq!(status, 200);
}
