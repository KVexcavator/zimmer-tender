use std::process::ExitCode;

use app::{AppState, Config, Storage, db};
use clap::{Parser, Subcommand};
use sqlx::postgres::PgConnectOptions;

const ADDRESS: &str = "0.0.0.0:3000";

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
    /// Печатает схему API для docs/openapi.json
    Openapi,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    match run(Cli::parse().command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Не через tracing: сообщение должно быть видно при любом RUST_LOG.
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(command: Commands) -> Result<(), String> {
    match command {
        Commands::Migrate => {
            let pool = connect_db(&app::config::migration_database_url()?).await?;
            sqlx::migrate!("./migrations")
                .run(&pool)
                .await
                .map_err(|e| format!("cannot apply migrations: {e}"))?;
            tracing::info!("database migrations completed");
        }
        Commands::Seed => {
            let config = Config::from_env()?;
            let pool = connect_db(&config.database_url).await?;
            app::seed::run(&pool).await?;
        }
        Commands::Openapi => {
            let schema = app::openapi::schema_json().map_err(|e| e.to_string())?;
            print!("{schema}");
        }
        Commands::Scheduler => {
            let config = Config::from_env()?;
            let stop = shutdown_signal()?;
            let pool = connect_db(&config.database_url).await?;
            tokio::select! {
                () = app::scheduler::run(pool, config.error_log_retention_days) => {}
                () = stop => tracing::info!("scheduler stopped"),
            }
        }
        Commands::Healthcheck => {
            let config = Config::from_env()?;
            let pool = connect_db(&config.database_url).await?;
            sqlx::query("SELECT 1")
                .execute(&pool)
                .await
                .map_err(|e| format!("database does not answer: {e}"))?;
            connect_storage(&config).await?;
        }
        Commands::Serve => {
            let config = Config::from_env()?;
            let stop = shutdown_signal()?;
            let pool = connect_db(&config.database_url).await?;
            let storage = connect_storage(&config).await?;
            let (errors, error_writer) = app::ErrorLog::start_with_writer(pool.clone());
            let state = AppState {
                errors,
                pool,
                database_url: config.database_url,
                storage,
                jwt_secret: config.jwt_secret,
                cookie_secure: config.cookie_secure,
            };
            let listener = tokio::net::TcpListener::bind(ADDRESS)
                .await
                .map_err(|e| format!("cannot listen on {ADDRESS}: {e}"))?;
            tracing::info!("API listening on {ADDRESS}");
            app::server::serve(listener, state, error_writer, stop)
                .await
                .map_err(|e| format!("server stopped: {e}"))?;
        }
    }

    Ok(())
}

/// В сообщении есть адрес, но нет пароля.
async fn connect_db(url: &str) -> Result<sqlx::PgPool, String> {
    let options: PgConnectOptions = url
        .parse()
        .map_err(|e| format!("invalid database URL: {e}"))?;
    let address = format!("{}:{}", options.get_host(), options.get_port());
    db::connect(url)
        .await
        .map_err(|e| format!("cannot connect to the database at {address}: {e}"))
}

/// Заодно проверяет, что хранилище отвечает и нужный бакет есть.
async fn connect_storage(config: &Config) -> Result<Storage, String> {
    Storage::connect(
        &config.s3_endpoint,
        &config.s3_region,
        &config.s3_bucket,
        &config.s3_access_key,
        &config.s3_secret_key,
    )
    .await
}

fn shutdown_signal() -> Result<impl Future<Output = ()> + Send + 'static, String> {
    app::server::shutdown_signal().map_err(|e| format!("cannot listen for signals: {e}"))
}
