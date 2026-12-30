use std::time::Duration;

use sqlx::{PgPool, postgres::PgPoolOptions};

pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        // Занятая или недоступная база: через 5 секунд ответ 503.
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
}
