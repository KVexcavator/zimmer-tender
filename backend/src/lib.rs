#![allow(dead_code)]
pub mod admin;
mod audit;
pub mod auth;
pub mod config;
pub mod db;
mod error;
pub mod http;
mod money;
pub mod openapi;
pub mod seed;
pub mod storage;
mod suppliers;

use sqlx::PgPool;

pub use config::Config;
pub use storage::Storage;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub database_url: String,
    pub storage: Storage,
    pub jwt_secret: String,
    pub cookie_secure: bool,
}
