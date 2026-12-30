use app::{AppState, Config, Storage, db};
use clap::{Parser, Subcommand};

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
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Migrate => {
            let url = app::config::migration_database_url().map_err(std::io::Error::other)?;
            let pool = db::connect(&url).await?;
            sqlx::migrate!("./migrations").run(&pool).await?;
            tracing::info!("database migrations completed");
        }
        Commands::Seed => {
            let config = Config::from_env().map_err(std::io::Error::other)?;
            let pool = db::connect(&config.database_url).await?;
            app::seed::run(&pool).await.map_err(std::io::Error::other)?;
        }
        Commands::Openapi => print!("{}", app::openapi::schema_json()?),
        Commands::Scheduler => {
            let config = Config::from_env().map_err(std::io::Error::other)?;
            let pool = db::connect(&config.database_url).await?;
            app::scheduler::run(pool, config.error_log_retention_days).await;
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
                errors: app::ErrorLog::start(pool.clone()),
                pool,
                database_url: config.database_url,
                storage,
                jwt_secret: config.jwt_secret,
                cookie_secure: config.cookie_secure,
            };
            let app = app::http::router(state);
            let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
            tracing::info!("API listening on 0.0.0.0:3000");
            axum::serve(listener, app).await?;
        }
    }

    Ok(())
}
