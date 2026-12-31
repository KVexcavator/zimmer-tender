pub mod admin;
mod audit;
pub mod auth;
mod categories;
pub mod config;
pub mod db;
mod error;
pub mod error_log;
mod extract;
pub mod http;
mod listing;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "деньги нужны закупкам, их ещё нет")
)]
mod money;
pub mod openapi;
pub mod scheduler;
pub mod seed;
pub mod server;
mod settings;
pub mod storage;
mod suppliers;
mod system;
mod tender_fields;
mod tender_stages;
mod tender_types;

use sqlx::PgPool;

pub use config::Config;
pub use error_log::ErrorLog;
pub use storage::Storage;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub errors: ErrorLog,
    pub database_url: String,
    pub storage: Storage,
    pub jwt_secret: String,
    pub cookie_secure: bool,
}
