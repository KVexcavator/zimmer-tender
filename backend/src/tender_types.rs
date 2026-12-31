//! Типы тендеров: администратор задаёт, из чего состоит тендер каждого вида.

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
use crate::tender_fields::{FieldSpec, check_specs};
use crate::tender_stages::{StageKind, StageSpec, check_stages};

/// Настройка типа, хранится в JSONB. Новый раздел добавляется с `#[serde(default)]`:
/// прежние версии написаны без него и должны читаться.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TenderTypeSettings {
    /// Пояснение для менеджера: когда выбирать этот тип.
    description: String,
    /// Поля в порядке показа.
    #[serde(default)]
    fields: Vec<FieldSpec>,
    /// Этапы в порядке проведения, хотя бы один.
    #[serde(default)]
    stages: Vec<StageSpec>,
}

impl TenderTypeSettings {
    fn trimmed(self) -> Self {
        Self {
            description: self.description.trim().to_string(),
            fields: self.fields.into_iter().map(FieldSpec::trimmed).collect(),
            stages: self.stages.into_iter().map(StageSpec::trimmed).collect(),
        }
    }
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct TenderType {
    id: i64,
    title: String,
    /// По отключённому типу нельзя создать новый тендер.
    is_active: bool,
    /// Номер текущей версии. Его нужно вернуть при сохранении.
    version: i32,
    #[schema(value_type = TenderTypeSettings)]
    settings: sqlx::types::Json<TenderTypeSettings>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateTenderTypeRequest {
    title: String,
    settings: TenderTypeSettings,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateTenderTypeRequest {
    title: String,
    is_active: bool,
    /// Версия, которую правили. Если текущая уже другая, сохранение отклоняется.
    version: i32,
    settings: TenderTypeSettings,
}

#[utoipa::path(
    get,
    path = "/api/admin/tender-types",
    tag = "admin",
    summary = "Типы тендеров",
    responses(
        (status = 200, description = "Все типы, включая отключённые", body = [TenderType]),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере", body = ErrorResponse),
        (status = 503, description = "Временно недоступно", body = ErrorResponse)
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _access: AdminAccess,
) -> Result<Json<Vec<TenderType>>, ApiError> {
    let types = sqlx::query_as(
        "SELECT t.id, t.title, t.is_active, t.version, v.settings \
         FROM tender_types t \
         JOIN tender_type_versions v ON v.type_id = t.id AND v.version = t.version \
         ORDER BY lower(t.title)",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(types))
}

#[utoipa::path(
    post,
    path = "/api/admin/tender-types",
    tag = "admin",
    summary = "Создание типа тендера",
    request_body = CreateTenderTypeRequest,
    responses(
        (status = 201, description = "Создан, версия 1", body = TenderType),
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
    ApiJson(body): ApiJson<CreateTenderTypeRequest>,
) -> Result<(StatusCode, Json<TenderType>), ApiError> {
    let (title, settings) = checked(&body.title, body.settings)?;

    let mut tx = state.pool.begin().await?;
    let (id, version) = insert(&mut tx, &title, &settings, Some(access.0.id)).await?;
    crate::audit::record(
        &mut tx,
        Some(access.0.id),
        AuditAction::TenderTypeCreate,
        AuditObject::TenderType,
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({"title": title, "version": version}),
    )
    .await?;
    tx.commit().await?;

    let created = TenderType {
        id,
        title,
        is_active: true,
        version,
        settings: sqlx::types::Json(settings),
    };
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    put,
    path = "/api/admin/tender-types/{id}",
    tag = "admin",
    summary = "Изменение типа тендера",
    description = "Создаёт новую версию. Тендеры, созданные раньше, остаются на своей.",
    params(("id" = i64, Path, description = "Тип тендера")),
    request_body = UpdateTenderTypeRequest,
    responses(
        (status = 200, description = "Сохранена новая версия", body = TenderType),
        (status = 400, description = "Ошибка в данных или нет изменений", body = ErrorResponse),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 404, description = "Не найдено", body = ErrorResponse),
        (status = 409, description = "Тип уже изменён или название занято", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<UpdateTenderTypeRequest>,
) -> Result<Json<TenderType>, ApiError> {
    let (title, settings) = checked(&body.title, body.settings)?;

    let mut tx = state.pool.begin().await?;
    // Блокировка отдельно от чтения настройки: дождавшись соседа, видим уже его версию.
    let (old_title, was_active, version): (String, bool, i32) = sqlx::query_as(
        "SELECT title, is_active, version FROM tender_types WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ErrorCode::TenderTypeNotFound)?;
    if version != body.version {
        return Err(ErrorCode::TenderTypeChanged.into());
    }
    let sqlx::types::Json(old_settings): sqlx::types::Json<TenderTypeSettings> =
        sqlx::query_scalar(
            "SELECT settings FROM tender_type_versions WHERE type_id = $1 AND version = $2",
        )
        .bind(id)
        .bind(version)
        .fetch_one(&mut *tx)
        .await?;
    let settings_changed = settings != old_settings;
    if !settings_changed && title == old_title && body.is_active == was_active {
        return Err(ErrorCode::NoChanges.into());
    }

    let next: i32 = sqlx::query_scalar(
        "UPDATE tender_types SET title = $1, is_active = $2, version = version + 1 \
         WHERE id = $3 RETURNING version",
    )
    .bind(&title)
    .bind(body.is_active)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    add_version(&mut tx, id, next, &settings, Some(access.0.id)).await?;
    // Сама настройка в журнал не копируется: обе версии остаются в базе.
    crate::audit::record(
        &mut tx,
        Some(access.0.id),
        AuditAction::TenderTypeUpdate,
        AuditObject::TenderType,
        Some(&id.to_string()),
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "title": {"from": old_title, "to": title},
            "is_active": {"from": was_active, "to": body.is_active},
            "version": {"from": version, "to": next},
            "settings_changed": settings_changed,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(TenderType {
        id,
        title,
        is_active: body.is_active,
        version: next,
        settings: sqlx::types::Json(settings),
    }))
}

/// Готовый тип от команды `seed`. Проходит те же проверки, что и ввод администратора.
pub async fn add_ready(
    conn: &mut sqlx::PgConnection,
    title: &str,
    settings: TenderTypeSettings,
) -> Result<(), ApiError> {
    let (title, settings) = checked(title, settings)?;
    insert(conn, &title, &settings, None).await?;
    Ok(())
}

async fn insert(
    conn: &mut sqlx::PgConnection,
    title: &str,
    settings: &TenderTypeSettings,
    author: Option<i64>,
) -> Result<(i64, i32), sqlx::Error> {
    let (id, version): (i64, i32) =
        sqlx::query_as("INSERT INTO tender_types (title) VALUES ($1) RETURNING id, version")
            .bind(title)
            .fetch_one(&mut *conn)
            .await?;
    add_version(conn, id, version, settings, author).await?;
    Ok((id, version))
}

/// Название и настройка без лишних пробелов или ошибки всех полей сразу.
fn checked(
    title: &str,
    settings: TenderTypeSettings,
) -> Result<(String, TenderTypeSettings), ApiError> {
    let settings = settings.trimmed();
    let mut errors = FieldErrors::default();
    errors.filled("title", title);
    let stages: Vec<StageKind> = settings.stages.iter().map(|s| s.kind).collect();
    check_specs(&settings.fields, &stages, "settings.fields", &mut errors);
    check_stages(&settings.stages, "settings.stages", &mut errors);
    errors.finish()?;
    Ok((title.trim().to_string(), settings))
}

async fn add_version(
    conn: &mut sqlx::PgConnection,
    type_id: i64,
    version: i32,
    settings: &TenderTypeSettings,
    author: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO tender_type_versions (type_id, version, settings, created_by) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(type_id)
    .bind(version)
    .bind(sqlx::types::Json(settings))
    .bind(author)
    .execute(conn)
    .await
    .map(|_| ())
}
