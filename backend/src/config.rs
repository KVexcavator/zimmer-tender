use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub s3_endpoint: String,
    pub s3_region: String,
    pub s3_bucket: String,
    pub s3_access_key: String,
    pub s3_secret_key: String,
    pub jwt_secret: String,
    pub cookie_secure: bool,
}

fn required(name: &str) -> Result<String, String> {
    env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("Required environment variable {name} is missing"))
}

/// Подключение владельца таблиц. Нужно только миграциям, API работает под `APP_DATABASE_URL`.
pub fn migration_database_url() -> Result<String, String> {
    required("DATABASE_URL")
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let jwt_secret = required("JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 bytes".into());
        }

        Ok(Self {
            database_url: required("APP_DATABASE_URL")?,
            s3_endpoint: required("S3_ENDPOINT")?,
            s3_region: env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
            s3_bucket: required("S3_BUCKET")?,
            s3_access_key: required("S3_ACCESS_KEY")?,
            s3_secret_key: required("S3_SECRET_KEY")?,
            jwt_secret,
            cookie_secure: env::var("COOKIE_SECURE").is_ok_and(|v| v.eq_ignore_ascii_case("true")),
        })
    }
}
