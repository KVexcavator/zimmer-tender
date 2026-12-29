use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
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
        .with_state(state)
}
