//! Тело и параметры запроса. Отказ приходит в общем формате ошибок.

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Path, Query, Request, rejection::JsonRejection},
    http::{StatusCode, request::Parts},
};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{ApiError, ErrorCode};

/// Тело запроса. Нулевой символ PostgreSQL хранить не умеет, поэтому он отклоняется сразу.
pub struct ApiJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<Value>::from_request(request, state).await?;
        if has_nul(&value) {
            return Err(ErrorCode::BadRequest.into());
        }
        // Текст ошибки serde содержит значения из запроса, поэтому никуда не пишется.
        let Ok(body) = serde_json::from_value(value) else {
            return Err(ErrorCode::BadRequest.into());
        };
        Ok(Self(body))
    }
}

fn has_nul(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains('\0'),
        Value::Array(items) => items.iter().any(has_nul),
        Value::Object(fields) => fields
            .iter()
            .any(|(name, value)| name.contains('\0') || has_nul(value)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection.status() {
            StatusCode::PAYLOAD_TOO_LARGE => ErrorCode::PayloadTooLarge,
            StatusCode::UNSUPPORTED_MEDIA_TYPE => ErrorCode::UnsupportedMediaType,
            _ => ErrorCode::BadRequest,
        }
        .into()
    }
}

/// Параметр адреса, например номер поставщика.
pub struct ApiPath<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned + Send> FromRequestParts<S> for ApiPath<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(Self(value)),
            // Ошибка в самом маршруте, а не в запросе.
            Err(error) if error.status().is_server_error() => Err(ApiError::internal(error)),
            Err(_) => Err(ErrorCode::BadRequest.into()),
        }
    }
}

/// Фильтры из строки запроса.
pub struct ApiQuery<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for ApiQuery<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // `%00` это нулевой символ, PostgreSQL его не примет.
        let has_nul = parts.uri.query().is_some_and(|query| query.contains("%00"));
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) if !has_nul => Ok(Self(value)),
            _ => Err(ErrorCode::BadRequest.into()),
        }
    }
}
