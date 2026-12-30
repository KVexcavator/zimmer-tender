use app::{AppState, Storage, http::router};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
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
        jwt_secret: "admin_users_test_secret_minimum_32".to_string(),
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

#[sqlx::test(migrations = "./migrations")]
async fn admin_users_create_list_and_update(pool: PgPool) {
    let admin_id = insert_user(&pool, "admin-crud@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin_id, "admin");

    let create_res = router(state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/users")
                .header("authorization", format!("Bearer {jwt}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "Expert.One@Example.KZ",
                        "password": "Password123!",
                        "full_name": "Эксперт Один",
                        "role": "expert"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created = body_json(create_res).await;
    let created_id = created["id"].as_i64().unwrap();
    assert_eq!(created["email"], "expert.one@example.kz");
    assert_eq!(created["role"], "expert");
    assert_eq!(created["is_active"], true);
    assert_eq!(created["must_change_password"], true);

    let audit_actor: Option<i64> = sqlx::query_scalar(
        "SELECT actor_id FROM audit_log WHERE action='user.create' AND object_id=$1",
    )
    .bind(created_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit_actor, Some(admin_id));

    let dup_res = router(state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/users")
                .header("authorization", format!("Bearer {jwt}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "expert.one@example.kz",
                        "password": "Password123!",
                        "full_name": "Дубль",
                        "role": "manager"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_res.status(), StatusCode::CONFLICT);

    let list_res = router(state.clone())
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/users")
                .header("authorization", format!("Bearer {jwt}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let users = body_json(list_res).await;
    assert_eq!(users.as_array().unwrap().len(), 2);

    let patch_res = router(state)
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/admin/users/{created_id}"))
                .header("authorization", format!("Bearer {jwt}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "full_name": "Руководитель Один",
                        "role": "approver"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_res.status(), StatusCode::OK);
    let updated = body_json(patch_res).await;
    assert_eq!(updated["full_name"], "Руководитель Один");
    assert_eq!(updated["role"], "approver");
}

async fn send(state: &AppState, jwt: &str, method: &str, uri: &str, body: Value) -> (u16, Value) {
    let response = router(state.clone())
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("authorization", format!("Bearer {jwt}"))
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    (response.status().as_u16(), body_json(response).await)
}

async fn role_and_active(pool: &PgPool, id: i64) -> (String, bool) {
    sqlx::query_as("SELECT role,is_active FROM users WHERE id=$1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn insert_refresh_token(pool: &PgPool, user_id: i64, hash: &str) {
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id,family_id,token_hash,expires_at) \
         VALUES ($1,gen_random_uuid(),$2,now()+interval '7 days')",
    )
    .bind(user_id)
    .bind(hash)
    .execute(pool)
    .await
    .unwrap();
}

async fn active_tokens(pool: &PgPool, user_id: i64) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM refresh_tokens WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_users_cannot_disable_or_demote_self(pool: PgPool) {
    let admin_id = insert_user(&pool, "admin-self@example.kz", "admin").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin_id, "admin");
    let uri = format!("/api/admin/users/{admin_id}");

    for (body, code) in [
        (json!({"is_active": false}), "CANNOT_DISABLE_SELF"),
        (json!({"role": "manager"}), "CANNOT_CHANGE_OWN_ROLE"),
    ] {
        let (status, response) = send(&state, &jwt, "PATCH", &uri, body).await;
        assert_eq!(status, 409);
        assert_eq!(response["code"], code);
    }
    assert_eq!(
        role_and_active(&pool, admin_id).await,
        ("admin".into(), true)
    );

    // Форма может прислать роль и активность без изменений.
    let body = json!({"full_name": "Новое имя", "role": "admin", "is_active": true});
    let (status, response) = send(&state, &jwt, "PATCH", &uri, body).await;
    assert_eq!(status, 200);
    assert_eq!(response["full_name"], "Новое имя");
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_users_disable_revokes_only_target_tokens(pool: PgPool) {
    let admin_id = insert_user(&pool, "admin-revoke@example.kz", "admin").await;
    let target = insert_user(&pool, "target@example.kz", "manager").await;
    let other = insert_user(&pool, "other@example.kz", "manager").await;
    insert_refresh_token(&pool, target, "target-1").await;
    insert_refresh_token(&pool, target, "target-2").await;
    insert_refresh_token(&pool, other, "other-1").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin_id, "admin");
    let uri = format!("/api/admin/users/{target}");

    let (status, _) = send(&state, &jwt, "PATCH", &uri, json!({"full_name": "Имя"})).await;
    assert_eq!(status, 200);
    assert_eq!(active_tokens(&pool, target).await, 2);

    let (status, response) = send(&state, &jwt, "PATCH", &uri, json!({"is_active": false})).await;
    assert_eq!(status, 200);
    assert_eq!(response["is_active"], false);
    assert_eq!(active_tokens(&pool, target).await, 0);
    assert_eq!(active_tokens(&pool, other).await, 1);

    let (actor, details): (Option<i64>, Value) = sqlx::query_as(
        "SELECT actor_id,details FROM audit_log \
         WHERE action='user.update' AND object_id=$1 ORDER BY id DESC LIMIT 1",
    )
    .bind(target.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(actor, Some(admin_id));
    assert_eq!(details["is_active"], json!({"from": true, "to": false}));
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_users_supplier_role_is_neither_assigned_nor_removed(pool: PgPool) {
    let admin_id = insert_user(&pool, "admin-supplier@example.kz", "admin").await;
    let supplier = insert_user(&pool, "supplier@example.kz", "supplier").await;
    let manager = insert_user(&pool, "manager@example.kz", "manager").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin_id, "admin");

    let body = json!({
        "email": "new@example.kz", "password": "Password123!",
        "full_name": "Новый", "role": "supplier"
    });
    let (status, _) = send(&state, &jwt, "POST", "/api/admin/users", body).await;
    assert_eq!(status, 400);

    let uri = format!("/api/admin/users/{manager}");
    let (status, _) = send(&state, &jwt, "PATCH", &uri, json!({"role": "supplier"})).await;
    assert_eq!(status, 400);
    assert_eq!(role_and_active(&pool, manager).await.0, "manager");

    let uri = format!("/api/admin/users/{supplier}");
    let (status, _) = send(&state, &jwt, "PATCH", &uri, json!({"role": "manager"})).await;
    assert_eq!(status, 409);
    assert_eq!(role_and_active(&pool, supplier).await.0, "supplier");

    // Отключить поставщика можно, роль при этом остаётся.
    let (status, _) = send(&state, &jwt, "PATCH", &uri, json!({"is_active": false})).await;
    assert_eq!(status, 200);
    assert_eq!(
        role_and_active(&pool, supplier).await,
        ("supplier".into(), false)
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_users_update_errors(pool: PgPool) {
    let admin_id = insert_user(&pool, "admin-errors@example.kz", "admin").await;
    let target = insert_user(&pool, "errors-target@example.kz", "manager").await;
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin_id, "admin");
    let uri = format!("/api/admin/users/{target}");

    for (uri, body, expected) in [
        (uri.as_str(), json!({}), 400),
        (uri.as_str(), json!({"email": "  "}), 400),
        (uri.as_str(), json!({"full_name": "  "}), 400),
        (
            uri.as_str(),
            json!({"email": "ADMIN-errors@example.kz"}),
            409,
        ),
        ("/api/admin/users/999999", json!({"full_name": "Нет"}), 404),
    ] {
        let (status, _) = send(&state, &jwt, "PATCH", uri, body.clone()).await;
        assert_eq!(status, expected, "{uri} {body}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_users_audit_failure_rolls_back_update(pool: PgPool) {
    let admin_id = insert_user(&pool, "admin-rollback@example.kz", "admin").await;
    let target = insert_user(&pool, "rollback@example.kz", "manager").await;
    insert_refresh_token(&pool, target, "rollback-1").await;
    sqlx::query(
        "ALTER TABLE audit_log ADD CONSTRAINT reject_update CHECK (action <> 'user.update')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let state = test_state(pool.clone()).await;
    let jwt = token(&state.jwt_secret, admin_id, "admin");
    let uri = format!("/api/admin/users/{target}");

    let (status, _) = send(&state, &jwt, "PATCH", &uri, json!({"is_active": false})).await;
    assert_eq!(status, 500);
    assert_eq!(
        role_and_active(&pool, target).await,
        ("manager".into(), true)
    );
    assert_eq!(active_tokens(&pool, target).await, 1);
}
