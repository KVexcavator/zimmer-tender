use app::{AppState, Storage, http::router};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use sqlx::{PgPool, Row};
use tower::ServiceExt;

fn token(secret: &str, sub: i64, role: &str) -> String {
    encode(
        &Header::default(),
        &serde_json::json!({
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
        jwt_secret: "role_matrix_test_secret_minimum_32".to_string(),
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
    .bind("Role Matrix User")
    .bind(role)
    .fetch_one(pool)
    .await
    .unwrap()
    .try_get("id")
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn role_matrix_no_token_is_unauthorized(pool: PgPool) {
    let state = test_state(pool).await;
    let paths = [
        ("GET", "/api/auth/me"),
        ("POST", "/api/auth/password"),
        ("POST", "/api/auth/logout"),
        ("GET", "/api/supplier/profile"),
        ("PUT", "/api/supplier/profile"),
        ("GET", "/api/suppliers"),
        ("GET", "/api/suppliers/1"),
        ("POST", "/api/suppliers/1/decision"),
        ("GET", "/api/admin/users"),
        ("GET", "/api/admin/audit"),
        ("GET", "/api/admin/errors"),
        ("GET", "/api/admin/system"),
        ("GET", "/api/admin/categories"),
        ("POST", "/api/admin/categories"),
        ("PATCH", "/api/admin/categories/1"),
        ("GET", "/api/admin/settings"),
        ("PUT", "/api/admin/settings"),
        ("GET", "/api/admin/tender-types"),
        ("POST", "/api/admin/tender-types"),
        ("PUT", "/api/admin/tender-types/1"),
        ("POST", "/api/admin/users"),
        ("PATCH", "/api/admin/users/1"),
        ("POST", "/api/admin/users/1/reset-password"),
    ];

    for (method, path) in paths {
        let response = router(state.clone())
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{method} {path}"
        );
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn role_matrix_wrong_role_is_forbidden_and_audited(pool: PgPool) {
    let supplier_id = insert_user(&pool, "role-matrix-supplier@example.kz", "supplier").await;
    let manager_id = insert_user(&pool, "role-matrix-manager@example.kz", "manager").await;
    let state = test_state(pool.clone()).await;
    let secret = state.jwt_secret.clone();

    let supplier_on_manager = router(state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/suppliers/1/decision")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, supplier_id, "supplier")),
                )
                .header("content-type", "application/json")
                .body(Body::from(
                    "{\"status\":\"accredited\",\"reason\":\"test\"}",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(supplier_on_manager.status(), StatusCode::FORBIDDEN);

    let manager_on_supplier = router(state.clone())
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/supplier/profile")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, manager_id, "manager")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(manager_on_supplier.status(), StatusCode::FORBIDDEN);

    let manager_on_admin = router(state.clone())
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/users")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, manager_id, "manager")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(manager_on_admin.status(), StatusCode::FORBIDDEN);

    let admin_id = insert_user(&pool, "role-matrix-admin@example.kz", "admin").await;
    let admin_on_users = router(state.clone())
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/users")
                .header(
                    "authorization",
                    format!("Bearer {}", token(&secret, admin_id, "admin")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_on_users.status(), StatusCode::OK);

    let denied: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM audit_log WHERE action='access.denied'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(denied >= 3, "all role denials must be audited");
}

#[sqlx::test(migrations = "./migrations")]
async fn role_matrix_public_routes(pool: PgPool) {
    let state = test_state(pool).await;

    let health = router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);

    let schema = router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(schema.status(), StatusCode::OK);
    let served = axum::body::to_bytes(schema.into_body(), usize::MAX)
        .await
        .unwrap();
    let served: serde_json::Value = serde_json::from_slice(&served).unwrap();
    let committed: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/openapi.json")).unwrap();
    assert_eq!(served, committed);

    let protected = router(state)
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/suppliers")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(protected.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn role_matrix_admin_users_only_for_admin(pool: PgPool) {
    let state = test_state(pool.clone()).await;
    let mut expected_denials = 0i64;

    for role in ["supplier", "manager", "expert", "approver"] {
        let id = insert_user(&pool, &format!("matrix-{role}@example.kz"), role).await;
        let jwt = token(&state.jwt_secret, id, role);
        for (method, path) in [
            ("GET", "/api/admin/users"),
            ("GET", "/api/admin/audit"),
            ("GET", "/api/admin/errors"),
            ("GET", "/api/admin/system"),
            ("GET", "/api/admin/categories"),
            ("POST", "/api/admin/categories"),
            ("PATCH", "/api/admin/categories/1"),
            ("GET", "/api/admin/settings"),
            ("PUT", "/api/admin/settings"),
            ("GET", "/api/admin/tender-types"),
            ("POST", "/api/admin/tender-types"),
            ("PUT", "/api/admin/tender-types/1"),
            ("POST", "/api/admin/users"),
            ("PATCH", "/api/admin/users/1"),
            ("POST", "/api/admin/users/1/reset-password"),
        ] {
            let response = router(state.clone())
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .header("authorization", format!("Bearer {jwt}"))
                        .header("content-type", "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{role} {method} {path}"
            );
            expected_denials += 1;
        }
    }

    let denied: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM audit_log WHERE action='access.denied'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(denied, expected_denials);
}
