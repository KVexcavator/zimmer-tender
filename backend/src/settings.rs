//! Настройки площадки: одна строка на всю систему, меняет администратор.

use axum::{Json, extract::State, http::HeaderMap};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::AppState;
use crate::audit::{AuditAction, AuditObject};
use crate::auth::AdminAccess;
use crate::error::{ApiError, ErrorCode, ErrorResponse, FieldCode, FieldErrors};
use crate::extract::ApiJson;
use crate::tender_stages::DAYS_MAX;

// Те же границы стоят в таблице `platform_settings`.
pub const EXTENSION_MAX: i32 = 30;
pub const PARTICIPANTS_MAX: i32 = 20;
pub const FILE_MB_MAX: i32 = 100;

#[derive(Debug, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub struct PlatformSettings {
    /// Наименьший срок приёма предложений, дней: от 1 до 365.
    min_days: i32,
    /// Если до конца приёма осталось меньше дней, правка тендера требует продлить срок: от 1 до 30.
    extension_days: i32,
    /// Сколько нужно участников, чтобы закупка состоялась: от 1 до 20.
    min_participants: i32,
    /// Наибольший размер одного файла, МБ: от 1 до 100.
    max_file_mb: i32,
    /// Номер правки. При сохранении передаётся тот, который меняли.
    version: i32,
}

#[utoipa::path(
    get,
    path = "/api/admin/settings",
    tag = "admin",
    summary = "Настройки площадки",
    responses(
        (status = 200, description = "Текущие значения", body = PlatformSettings),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере", body = ErrorResponse),
        (status = 503, description = "Временно недоступно", body = ErrorResponse)
    )
)]
pub async fn get(
    State(state): State<AppState>,
    _access: AdminAccess,
) -> Result<Json<PlatformSettings>, ApiError> {
    let settings = sqlx::query_as("SELECT * FROM platform_settings")
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(settings))
}

#[utoipa::path(
    put,
    path = "/api/admin/settings",
    tag = "admin",
    summary = "Изменение настроек площадки",
    request_body = PlatformSettings,
    responses(
        (status = 200, description = "Сохранено", body = PlatformSettings),
        (status = 400, description = "Значение вне границ или нет изменений", body = ErrorResponse),
        (status = 401, description = "Нет входа", body = ErrorResponse),
        (status = 403, description = "Недостаточно прав", body = ErrorResponse),
        (status = 409, description = "Настройки уже изменил кто-то другой", body = ErrorResponse),
        (status = 500, description = "Поломка на сервере, изменения не сохранены", body = ErrorResponse),
        (status = 503, description = "Временно недоступно, изменения не сохранены", body = ErrorResponse)
    )
)]
pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    access: AdminAccess,
    ApiJson(new): ApiJson<PlatformSettings>,
) -> Result<Json<PlatformSettings>, ApiError> {
    let mut errors = FieldErrors::default();
    for (field, value, max, code) in [
        ("min_days", new.min_days, DAYS_MAX, FieldCode::DaysRange),
        (
            "extension_days",
            new.extension_days,
            EXTENSION_MAX,
            FieldCode::ExtensionRange,
        ),
        (
            "min_participants",
            new.min_participants,
            PARTICIPANTS_MAX,
            FieldCode::ParticipantsRange,
        ),
        (
            "max_file_mb",
            new.max_file_mb,
            FILE_MB_MAX,
            FieldCode::FileSizeRange,
        ),
    ] {
        errors.require((1..=max).contains(&value), field, code);
    }
    errors.finish()?;

    let mut tx = state.pool.begin().await?;
    let old: PlatformSettings = sqlx::query_as("SELECT * FROM platform_settings FOR UPDATE")
        .fetch_one(&mut *tx)
        .await?;
    if new.version != old.version {
        return Err(ErrorCode::SettingsChanged.into());
    }
    let values = |s: &PlatformSettings| {
        (
            s.min_days,
            s.extension_days,
            s.min_participants,
            s.max_file_mb,
        )
    };
    if values(&new) == values(&old) {
        return Err(ErrorCode::NoChanges.into());
    }

    let version = sqlx::query_scalar(
        "UPDATE platform_settings SET min_days = $1, extension_days = $2, \
         min_participants = $3, max_file_mb = $4, version = version + 1 RETURNING version",
    )
    .bind(new.min_days)
    .bind(new.extension_days)
    .bind(new.min_participants)
    .bind(new.max_file_mb)
    .fetch_one(&mut *tx)
    .await?;
    crate::audit::record(
        &mut tx,
        Some(access.0.id),
        AuditAction::SettingsUpdate,
        AuditObject::Settings,
        None,
        crate::auth::ip(&headers).as_deref(),
        serde_json::json!({
            "min_days": {"from": old.min_days, "to": new.min_days},
            "extension_days": {"from": old.extension_days, "to": new.extension_days},
            "min_participants": {"from": old.min_participants, "to": new.min_participants},
            "max_file_mb": {"from": old.max_file_mb, "to": new.max_file_mb},
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(PlatformSettings { version, ..new }))
}
