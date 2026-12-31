//! Все интеграционные тесты собираются в одну программу: так быстрее сборка.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "паника в тесте и есть его провал"
)]

mod admin_users;
mod api_errors;
mod app_role;
mod audit_events;
mod audit_guard;
mod audit_view;
mod auth_extractor;
mod categories;
mod error_log;
mod error_view;
mod field_errors;
mod health;
mod login_attempts;
mod openapi;
mod password_reset;
mod refresh_rotation;
mod request_errors;
mod role_matrix;
mod seed;
mod settings;
mod supplier_registration;
mod supplier_status;
mod system;
mod tender_types;
