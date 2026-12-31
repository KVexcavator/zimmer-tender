use std::{any::Any, sync::Arc};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use serde::Serialize;
use tower_http::catch_panic::CatchPanicLayer;
use utoipa::{OpenApi, ToSchema};

use crate::{
    AppState,
    error::{ApiError, ErrorCode},
    error_log::{ErrorLog, RequestContext},
    storage::Storage,
};

#[derive(Clone)]
pub struct HealthState {
    pub database_url: String,
    pub storage: Storage,
}

#[derive(Serialize, ToSchema)]
pub struct HealthResponse {
    pub api: &'static str,
    pub db: &'static str,
    pub s3: &'static str,
}

#[utoipa::path(
    get,
    path = "/api/health",
    tag = "system",
    summary = "Состояние системы",
    responses(
        (status = 200, description = "Всё работает", body = HealthResponse),
        (status = 503, description = "База или S3 недоступны", body = HealthResponse)
    ),
    security(())
)]
pub async fn health(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    let db_ok = sqlx::query("SELECT 1").execute(&state.pool).await.is_ok();
    let s3_ok = state.storage.is_available().await;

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

async fn openapi() -> Json<utoipa::openapi::OpenApi> {
    Json(crate::openapi::ApiDoc::openapi())
}

/// Единственное место, где сбой попадает в журнал, а ошибка получает тело с номером.
/// Паника в обработчике становится обычным ответом `500`, сервер работает дальше.
pub fn handle_failures(router: Router, errors: ErrorLog) -> Router {
    router
        .layer(CatchPanicLayer::custom(panic_response))
        .layer(middleware::from_fn_with_state(errors, report_failure))
}

async fn report_failure(
    State(errors): State<ErrorLog>,
    mut request: Request,
    next: Next,
) -> Response {
    let context = RequestContext::new(request.method().as_str(), request.uri().path());
    request.extensions_mut().insert(context.clone());

    let mut response = next.run(request).await;
    if let Some(error) = response.extensions_mut().remove::<Arc<ApiError>>() {
        let status = response.status();
        if status.is_server_error() {
            errors.request_failed(&context, error.code(), error.cause());
        }
        let allow = response.headers_mut().remove(header::ALLOW);
        response = (status, Json(error.body(&context.id))).into_response();
        if let Some(allow) = allow {
            response.headers_mut().insert(header::ALLOW, allow);
        }
    }
    if let Ok(id) = HeaderValue::from_str(&context.id) {
        response.headers_mut().insert("x-request-id", id);
    }
    response
}

fn panic_response(panic: Box<dyn Any + Send>) -> Response {
    let text = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("неизвестная причина");
    ApiError::internal(format!("паника: {text}")).into_response()
}

/// Формы маленькие. Лимит меньше, чем у nginx (1 МБ), чтобы ответ был в общем формате.
const BODY_LIMIT: usize = 256 * 1024;

pub fn router(state: AppState) -> Router {
    let errors = state.errors.clone();
    let routes = Router::new()
        .route("/api/health", get(health))
        .route("/api/openapi.json", get(openapi))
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
        .route("/api/admin/audit", get(crate::audit::list))
        .route("/api/admin/errors", get(crate::error_log::list))
        .route("/api/admin/system", get(crate::system::status))
        .route(
            "/api/admin/categories",
            get(crate::categories::list).post(crate::categories::create),
        )
        .route(
            "/api/admin/categories/{id}",
            patch(crate::categories::update),
        )
        .route(
            "/api/admin/settings",
            get(crate::settings::get).put(crate::settings::update),
        )
        .route(
            "/api/admin/tender-types",
            get(crate::tender_types::list).post(crate::tender_types::create),
        )
        .route(
            "/api/admin/tender-types/{id}",
            put(crate::tender_types::update),
        )
        .route("/api/admin/users/{id}", patch(crate::admin::update_user))
        .route(
            "/api/admin/users/{id}/reset-password",
            post(crate::admin::reset_password),
        )
        .fallback(async || ApiError::from(ErrorCode::RouteNotFound))
        .method_not_allowed_fallback(async || ApiError::from(ErrorCode::MethodNotAllowed))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(state);
    handle_failures(routes, errors)
}
