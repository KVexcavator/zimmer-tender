#![allow(dead_code)]

mod audit;
mod auth;
mod config;
mod db;
mod error;
mod http;
mod money;
mod seed;
mod storage;
mod suppliers;

use clap::{Parser, Subcommand};
use sqlx::PgPool;

use config::Config;
use storage::Storage;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub database_url: String,
    pub storage: Storage,
    pub jwt_secret: String,
    pub cookie_secure: bool,
}

#[derive(Parser)]
#[command(name = "app", version, about = "Zimmer Tender API")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Serve,
    Migrate,
    Scheduler,
    Seed,
    Healthcheck,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Migrate => {
            let config = Config::from_env().map_err(std::io::Error::other)?;
            let pool = db::connect(&config.database_url).await?;
            sqlx::migrate!("./migrations").run(&pool).await?;
            tracing::info!("database migrations completed");
        }
        Commands::Seed => {
            let config = Config::from_env().map_err(std::io::Error::other)?;
            let pool = db::connect(&config.database_url).await?;
            seed::run(&pool).await.map_err(std::io::Error::other)?;
        }
        Commands::Scheduler => {
            tracing::info!("scheduler started");
            loop {
                tracing::info!("scheduler heartbeat");
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            }
        }
        Commands::Healthcheck => {
            let config = Config::from_env().map_err(std::io::Error::other)?;
            let pool = db::connect(&config.database_url).await?;
            sqlx::query("SELECT 1").execute(&pool).await?;
            let storage = Storage::connect(
                &config.s3_endpoint,
                &config.s3_region,
                &config.s3_bucket,
                &config.s3_access_key,
                &config.s3_secret_key,
            )
            .await
            .map_err(std::io::Error::other)?;
            storage
                .client
                .head_bucket()
                .bucket(&storage.bucket)
                .send()
                .await
                .map_err(|e| std::io::Error::other(e.to_string()))?;
        }
        Commands::Serve => {
            let config = Config::from_env().map_err(std::io::Error::other)?;
            let pool = db::connect(&config.database_url).await?;
            let storage = Storage::connect(
                &config.s3_endpoint,
                &config.s3_region,
                &config.s3_bucket,
                &config.s3_access_key,
                &config.s3_secret_key,
            )
            .await
            .map_err(std::io::Error::other)?;

            let state = AppState {
                pool,
                database_url: config.database_url,
                storage,
                jwt_secret: config.jwt_secret,
                cookie_secure: config.cookie_secure,
            };
            let app = http::router(state);
            let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
            tracing::info!("API listening on 0.0.0.0:3000");
            axum::serve(listener, app).await?;
        }
    }

    Ok(())
}
