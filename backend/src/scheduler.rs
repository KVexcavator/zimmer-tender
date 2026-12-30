//! Фоновые задачи. Ошибка задачи пишется в журнал сбоев и не останавливает планировщик.

use std::time::Duration;

use sqlx::PgPool;

use crate::{
    error::ApiError,
    error_log::{self, ErrorLog},
};

const HEARTBEAT: Duration = Duration::from_secs(60);
const PURGE_EVERY: Duration = Duration::from_secs(60 * 60);

pub async fn run(pool: PgPool, retention_days: i32) {
    let errors = ErrorLog::start(pool.clone());
    let mut heartbeat = tokio::time::interval(HEARTBEAT);
    let mut purge = tokio::time::interval(PURGE_EVERY);
    tracing::info!(retention_days, "scheduler started");
    loop {
        tokio::select! {
            _ = heartbeat.tick() => tracing::info!("scheduler heartbeat"),
            _ = purge.tick() => purge_errors(&pool, &errors, retention_days).await,
        }
    }
}

async fn purge_errors(pool: &PgPool, errors: &ErrorLog, retention_days: i32) {
    match error_log::purge(pool, retention_days).await {
        Ok(deleted) => tracing::info!(deleted, "old failures purged"),
        Err(error) => {
            let error = ApiError::from(error);
            errors.scheduler_failed(error.code(), error.cause());
        }
    }
}
