use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch, post},
};
use serde::Serialize;

use crate::{AppState, storage::Storage};

#[derive(Clone)]
pub struct HealthState {
    pub database_url: String,
    pub storage: Storage,
}

#[derive(Serialize)]
pub struct HealthResponse {
    pub api: &'static str,
    pub db: &'static str,
    pub s3: &'static str,
}

async fn health(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    let db_ok = sqlx::query("SELECT 1").execute(&state.pool).await.is_ok();
    let s3_ok = state
        .storage
        .client
        .head_bucket()
        .bucket(&state.storage.bucket)
        .send()
        .await
        .is_ok();

    if db_ok && s3_ok {
        (
            StatusCode::OK,
            Json(HealthResponse {
                api: "ok",
                db: "ok",
                s3: "ok",
            }),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthResponse {
                api: "ok",
                db: if db_ok { "ok" } else { "error" },
                s3: if s3_ok { "ok" } else { "error" },
            }),
        )
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/register", post(crate::auth::register))
        .route("/api/auth/login", post(crate::auth::login))
        .route("/api/auth/logout", post(crate::auth::logout))
        .route("/api/auth/refresh", post(crate::auth::refresh))
        .route("/api/auth/me", get(crate::auth::me))
        .route("/api/auth/password", post(crate::auth::password))
        .route(
            "/api/supplier/profile",
            get(crate::suppliers::profile).put(crate::suppliers::update_profile),
        )
        .route("/api/suppliers", get(crate::suppliers::list_suppliers))
        .route(
            "/api/suppliers/{id}",
            get(crate::suppliers::supplier_detail),
        )
        .route(
            "/api/suppliers/{id}/decision",
            post(crate::suppliers::decide),
        )
        .route(
            "/api/admin/users",
            get(crate::admin::list_users).post(crate::admin::create_user),
        )
        .route("/api/admin/users/{id}", patch(crate::admin::update_user))
        .route(
            "/api/admin/users/{id}/reset-password",
            post(crate::admin::reset_password),
        )
        .with_state(state)
}
