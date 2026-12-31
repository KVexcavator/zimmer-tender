//! Единственный путь ошибок API: сбой → `ApiError` → ответ с кодом и запись причины.

use std::{collections::BTreeMap, fmt, sync::Arc};

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Коды ошибок. Новый код добавляется здесь, в `docs/openapi.json` и в тексты фронта.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    BadRequest,
    PayloadTooLarge,
    UnsupportedMediaType,
    RouteNotFound,
    MethodNotAllowed,
    ValidationError,
    NoChanges,
    InvalidCurrentPassword,
    Unauthorized,
    AccountDisabled,
    InvalidCredentials,
    Forbidden,
    PasswordChangeRequired,
    UserNotFound,
    SupplierNotFound,
    EmailTaken,
    BinTaken,
    CannotDisableSelf,
    CannotChangeOwnRole,
    CannotResetOwnPassword,
    SupplierRoleFixed,
    ProfileBlocked,
    StatusChanged,
    TenderTypeNotFound,
    TenderTypeChanged,
    TenderTypeTitleTaken,
    CategoryNotFound,
    CategoryTitleTaken,
    SettingsChanged,
    TooManyAttempts,
    InternalError,
    ServiceUnavailable,
}

impl ErrorCode {
    pub fn status(self) -> StatusCode {
        match self {
            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::BadRequest
            | Self::ValidationError
            | Self::NoChanges
            | Self::InvalidCurrentPassword => StatusCode::BAD_REQUEST,
            Self::Unauthorized | Self::AccountDisabled | Self::InvalidCredentials => {
                StatusCode::UNAUTHORIZED
            }
            Self::Forbidden | Self::PasswordChangeRequired => StatusCode::FORBIDDEN,
            Self::RouteNotFound
            | Self::UserNotFound
            | Self::SupplierNotFound
            | Self::TenderTypeNotFound
            | Self::CategoryNotFound => StatusCode::NOT_FOUND,
            Self::EmailTaken
            | Self::BinTaken
            | Self::CannotDisableSelf
            | Self::CannotChangeOwnRole
            | Self::CannotResetOwnPassword
            | Self::SupplierRoleFixed
            | Self::ProfileBlocked
            | Self::StatusChanged
            | Self::TenderTypeChanged
            | Self::TenderTypeTitleTaken
            | Self::CategoryTitleTaken
            | Self::SettingsChanged => StatusCode::CONFLICT,
            Self::TooManyAttempts => StatusCode::TOO_MANY_REQUESTS,
            Self::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
            Self::ServiceUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

/// Код в том же виде, что и в ответе: `INTERNAL_ERROR`.
impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

/// Что не так с отдельным полем запроса.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FieldCode {
    Required,
    EmailFormat,
    BinFormat,
    TooShort,
    SameAsCurrent,
    Wrong,
    NotAllowed,
    Taken,
    /// Повтор внутри одного списка.
    Duplicate,
    /// Имя поля: латиница, цифры и `_`.
    KeyFormat,
    NoStages,
    /// Переторжка раньше коммерческого этапа.
    RebidOrder,
    DaysRange,
    ExtensionRange,
    ParticipantsRange,
    FileSizeRange,
    /// У этапа не бывает критериев.
    NotScored,
    WeightRange,
    /// Сумма весов не 100.
    WeightTotal,
    /// Ценовой критерий не у коммерческого этапа.
    PriceStage,
    OnePrice,
    /// В переторжке подаётся только цена.
    PriceOnly,
    /// Такого этапа нет в типе.
    StageMissing,
    /// Поле поставщика видят только сотрудники.
    StaffOnly,
    TwoOptions,
    /// В типе тендера нет такого поля.
    Unknown,
    SingleLine,
    IntegerFormat,
    AmountFormat,
    DateFormat,
}

impl FieldCode {
    /// Числа, которые фронт подставит в текст.
    fn params(self) -> BTreeMap<&'static str, usize> {
        match self {
            Self::BinFormat => BTreeMap::from([("length", crate::suppliers::BIN_LENGTH)]),
            Self::TooShort => BTreeMap::from([("min", crate::auth::PASSWORD_MIN_CHARS)]),
            Self::DaysRange => range(crate::tender_stages::DAYS_MAX),
            Self::ExtensionRange => range(crate::settings::EXTENSION_MAX),
            Self::ParticipantsRange => range(crate::settings::PARTICIPANTS_MAX),
            Self::FileSizeRange => range(crate::settings::FILE_MB_MAX),
            Self::WeightRange => range(crate::tender_stages::WEIGHT_TOTAL),
            _ => BTreeMap::new(),
        }
    }
}

/// Допустимо от 1 до `max`.
fn range(max: i32) -> BTreeMap<&'static str, usize> {
    BTreeMap::from([("min", 1), ("max", max.unsigned_abs() as usize)])
}

/// Ошибка одного поля: код и числа для текста.
#[derive(Debug, Serialize, ToSchema)]
pub struct FieldError {
    pub code: FieldCode,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false, value_type = BTreeMap<String, usize>, example = json!({"length": 12}))]
    pub params: BTreeMap<&'static str, usize>,
}

/// Единый формат ошибок API. Тексты для пользователя живут на фронте, в `src/errors/texts.ts`.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    pub code: ErrorCode,
    /// Ошибки отдельных полей по имени. Вложенное поле задано путём: `settings.fields.0.title`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false, value_type = BTreeMap<String, FieldError>, example = json!({"bin": {"code": "BIN_FORMAT", "params": {"length": 12}}}))]
    pub fields: BTreeMap<String, FieldError>,
    /// Номер обращения. Он же в заголовке `x-request-id` и в журнале сбоев.
    #[schema(example = "7f3a9c21")]
    pub request_id: String,
}

/// Ошибка обработчика. Причина нужна для поиска поломки и в ответ не попадает.
#[derive(Debug)]
pub struct ApiError {
    code: ErrorCode,
    fields: BTreeMap<String, FieldCode>,
    cause: Option<String>,
}

impl ApiError {
    /// Поломка на нашей стороне с причиной.
    pub fn internal(cause: impl fmt::Display) -> Self {
        Self::from(ErrorCode::InternalError).caused_by(cause)
    }

    pub fn on_field(mut self, field: &str, code: FieldCode) -> Self {
        self.fields.insert(field.to_string(), code);
        self
    }

    fn caused_by(mut self, cause: impl fmt::Display) -> Self {
        self.cause = Some(cause.to_string());
        self
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn cause(&self) -> &str {
        self.cause.as_deref().unwrap_or("причина не указана")
    }

    pub fn body(&self, request_id: &str) -> ErrorResponse {
        let fields = self.fields.iter().map(|(name, code)| {
            let params = code.params();
            (
                name.clone(),
                FieldError {
                    code: *code,
                    params,
                },
            )
        });
        ErrorResponse {
            code: self.code,
            fields: fields.collect(),
            request_id: request_id.to_string(),
        }
    }
}

impl From<ErrorCode> for ApiError {
    fn from(code: ErrorCode) -> Self {
        Self {
            code,
            fields: BTreeMap::new(),
            cause: None,
        }
    }
}

/// Единственное место, где ошибка базы превращается в ответ.
impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        let constraint = error
            .as_database_error()
            .filter(|e| e.is_unique_violation())
            .and_then(|e| e.constraint());
        match constraint {
            Some("users_email_nocase") => {
                Self::from(ErrorCode::EmailTaken).on_field("email", FieldCode::Taken)
            }
            Some("suppliers_bin_key") => {
                Self::from(ErrorCode::BinTaken).on_field("bin", FieldCode::Taken)
            }
            Some("tender_types_title_nocase") => {
                Self::from(ErrorCode::TenderTypeTitleTaken).on_field("title", FieldCode::Taken)
            }
            Some("categories_title_nocase") => {
                Self::from(ErrorCode::CategoryTitleTaken).on_field("title", FieldCode::Taken)
            }
            _ if is_unavailable(&error) => {
                Self::from(ErrorCode::ServiceUnavailable).caused_by(describe(&error))
            }
            _ => Self::internal(describe(&error)),
        }
    }
}

/// Код, текст и ограничение. `DETAIL` не берём: там бывают данные пользователей.
fn describe(error: &sqlx::Error) -> String {
    let Some(error) = error.as_database_error() else {
        return error.to_string();
    };
    let code = error.code().unwrap_or_default();
    let constraint = error.constraint().unwrap_or("нет");
    format!("SQL {code}: {}, ограничение: {constraint}", error.message())
}

/// База не отвечает: повторить позже имеет смысл.
pub fn is_unavailable(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::PoolTimedOut
        | sqlx::Error::PoolClosed
        | sqlx::Error::WorkerCrashed => true,
        // 08: обрыв связи, 57P: остановка или запуск сервера, 53300: кончились подключения.
        sqlx::Error::Database(error) => error.code().is_some_and(|code| {
            code.starts_with("08") || code.starts_with("57P") || code == "53300"
        }),
        _ => false,
    }
}

impl From<jsonwebtoken::errors::Error> for ApiError {
    fn from(error: jsonwebtoken::errors::Error) -> Self {
        Self::internal(error)
    }
}

/// Тело ответа добавляет слой `http::handle_failures`: только он знает номер обращения.
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut response = self.code.status().into_response();
        response.extensions_mut().insert(Arc::new(self));
        response
    }
}

/// Собирает ошибки всех полей, чтобы показать их разом.
#[derive(Default)]
pub struct FieldErrors(BTreeMap<String, FieldCode>);

impl FieldErrors {
    /// Запоминает первую ошибку поля.
    pub fn require(&mut self, valid: bool, field: impl Into<String>, code: FieldCode) {
        if !valid {
            self.0.entry(field.into()).or_insert(code);
        }
    }

    pub fn filled(&mut self, field: impl Into<String>, value: &str) {
        self.require(!value.trim().is_empty(), field, FieldCode::Required);
    }

    pub fn email(&mut self, email: &str) {
        let valid = email
            .trim()
            .split_once('@')
            .is_some_and(|(name, domain)| !name.is_empty() && !domain.is_empty());
        self.require(valid, "email", FieldCode::EmailFormat);
    }

    pub fn password(&mut self, password: &str) {
        // Символы, а не байты: русская буква занимает два.
        let valid = password.chars().count() >= crate::auth::PASSWORD_MIN_CHARS;
        self.require(valid, "password", FieldCode::TooShort);
    }

    pub fn finish(self) -> Result<(), ApiError> {
        if self.0.is_empty() {
            return Ok(());
        }
        Err(ApiError {
            code: ErrorCode::ValidationError,
            fields: self.0,
            cause: None,
        })
    }
}
