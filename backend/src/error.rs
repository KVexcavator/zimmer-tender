use std::collections::BTreeMap;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

/// Единый формат ошибок API.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    #[schema(example = "VALIDATION_ERROR")]
    pub code: &'static str,
    /// Текст для пользователя.
    pub message: String,
    /// Ошибки отдельных полей запроса: имя поля и текст.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false, example = json!({"bin": "БИН должен содержать 12 цифр"}))]
    pub fields: BTreeMap<&'static str, String>,
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    body: ErrorResponse,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: &str) -> Self {
        Self {
            status,
            body: ErrorResponse {
                code,
                message: message.to_string(),
                fields: BTreeMap::new(),
            },
        }
    }

    pub fn database() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "DATABASE_ERROR",
            "Ошибка базы данных, попробуйте ещё раз",
        )
    }

    pub fn not_found(message: &str) -> Self {
        Self::new(StatusCode::NOT_FOUND, "NOT_FOUND", message)
    }

    pub fn conflict(message: &str) -> Self {
        Self::new(StatusCode::CONFLICT, "CONFLICT", message)
    }

    pub fn validation(message: &str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "VALIDATION_ERROR", message)
    }

    /// Привязывает текст ошибки к полю формы.
    pub fn on_field(mut self, field: &'static str) -> Self {
        self.body.fields.insert(field, self.body.message.clone());
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}

/// Собирает ошибки всех полей, чтобы показать их разом.
#[derive(Default)]
pub struct FieldErrors(BTreeMap<&'static str, String>);

impl FieldErrors {
    pub fn require(&mut self, valid: bool, field: &'static str, message: &str) {
        if !valid {
            self.0.entry(field).or_insert_with(|| message.to_string());
        }
    }

    pub fn email(&mut self, email: &str) {
        let valid = email
            .trim()
            .split_once('@')
            .is_some_and(|(name, domain)| !name.is_empty() && !domain.is_empty());
        self.require(valid, "email", "Укажите email в виде name@example.kz");
    }

    pub fn password(&mut self, password: &str) {
        self.require(
            crate::auth::password_is_long_enough(password),
            "password",
            crate::auth::PASSWORD_TOO_SHORT,
        );
    }

    pub fn finish(self) -> Result<(), ApiError> {
        let mut messages = self.0.values();
        let error = match (messages.next(), messages.next()) {
            (None, _) => return Ok(()),
            (Some(only), None) => ApiError::validation(only),
            _ => ApiError::validation("Проверьте заполнение полей"),
        };
        Err(ApiError {
            body: ErrorResponse {
                fields: self.0,
                ..error.body
            },
            ..error
        })
    }
}
