//! Категории закупок: простой список, который ведёт администратор.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::AppState;
use crate::audit::{AuditAction, AuditObject};
use crate::auth::AdminAccess;
use crate::error::{ApiError, ErrorCode, ErrorResponse, FieldErrors};
use crate::extract::{ApiJson, ApiPath};

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct Category {
    id: i64,
    title: String,
    /// Отключённую категорию нельзя выбрать для нового тендера.
    is_active: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateCategoryRequest {
    title: String,
}

/// Меняются только переданные поля.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateCategoryRequest {
    title: Option<String>,
    is_active: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/api/admin/categories",
    tag = "admin",
    summary = "Категории закупок",
    responses(
        (status = 200, description = "Все категории, включая отключённые", body = [Category]),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере", body = ErrorResponse),
        (status = 503, description = "Временно недоступно", body = ErrorResponse)
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _access: AdminAccess,
) -> Result<Json<Vec<Category>>, ApiError> {
    let categories =
        sqlx::query_as("SELECT id, title, is_active FROM categories ORDER BY lower(title)")
            .fetch_all(&state.pool)
            .await?;
    Ok(Json(categories))
}

#[utoipa::path(
    post,
    path = "/api/admin/categories",
    tag = "admin",
    summary = "Создание категории",
    request_body = CreateCategoryRequest,
    responses(
        (status = 201, description = "Создана", body = Category),
        (status = 400, description = "Ошибка в данных", body = ErrorResponse),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 409, description = "Название занято", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    ApiJson(body): ApiJson<CreateCategoryRequest>,
) -> Result<(StatusCode, Json<Category>), ApiError> {
    let title = checked(&body.title)?;
    let mut tx = state.pool.begin().await?;
    let category: Category =
        sqlx::query_as("INSERT INTO categories (title) VALUES ($1) RETURNING id, title, is_active")
            .bind(title)
            .fetch_one(&mut *tx)
            .await?;
    crate::audit::record(
        &mut tx,
        Some(access.0.id),
        AuditAction::CategoryCreate,
        AuditObject::Category,
        Some(&category.id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({"title": category.title}),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(category)))
}

#[utoipa::path(
    patch,
    path = "/api/admin/categories/{id}",
    tag = "admin",
    summary = "Переименование, отключение и включение категории",
    params(("id" = i64, Path, description = "Категория")),
    request_body = UpdateCategoryRequest,
    responses(
        (status = 200, description = "Сохранена", body = Category),
        (status = 400, description = "Ошибка в данных или нет изменений", body = ErrorResponse),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 404, description = "Не найдена", body = ErrorResponse),
        (status = 409, description = "Название занято", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<UpdateCategoryRequest>,
) -> Result<Json<Category>, ApiError> {
    let title = body.title.as_deref().map(checked).transpose()?;

    let mut tx = state.pool.begin().await?;
    let old: Category =
        sqlx::query_as("SELECT id, title, is_active FROM categories WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ErrorCode::CategoryNotFound)?;
    let new = Category {
        id,
        title: title.map_or_else(|| old.title.clone(), str::to_string),
        is_active: body.is_active.unwrap_or(old.is_active),
    };
    if new.title == old.title && new.is_active == old.is_active {
        return Err(ErrorCode::NoChanges.into());
    }
    sqlx::query("UPDATE categories SET title = $1, is_active = $2 WHERE id = $3")
        .bind(&new.title)
        .bind(new.is_active)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    crate::audit::record(
        &mut tx,
        Some(access.0.id),
        AuditAction::CategoryUpdate,
        AuditObject::Category,
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "title": {"from": old.title, "to": new.title},
            "is_active": {"from": old.is_active, "to": new.is_active},
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(new))
}

fn checked(title: &str) -> Result<&str, ApiError> {
    let mut errors = FieldErrors::default();
    errors.filled("title", title);
    errors.finish()?;
    Ok(title.trim())
}
