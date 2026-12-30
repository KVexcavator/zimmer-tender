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
    /// Сколько дней хранить журнал сбоев.
    pub error_log_retention_days: i32,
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

/// По умолчанию 30 дней.
fn retention_days(value: Option<String>) -> Result<i32, String> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(30);
    };
    let days = value.trim().parse().ok();
    days.filter(|days| (1..=3650).contains(days)).ok_or_else(|| {
        format!("ERROR_LOG_RETENTION_DAYS must be a whole number of days from 1 to 3650, got '{value}'")
    })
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
            error_log_retention_days: retention_days(env::var("ERROR_LOG_RETENTION_DAYS").ok())?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::retention_days;

    #[test]
    fn retention_days_accepts_only_reasonable_numbers() {
        assert_eq!(retention_days(None), Ok(30));
        assert_eq!(retention_days(Some(String::new())), Ok(30));
        assert_eq!(retention_days(Some("7".into())), Ok(7));
        for bad in ["0", "-1", "3651", "месяц", "1.5"] {
            let error = retention_days(Some(bad.into())).unwrap_err();
            assert!(error.contains("ERROR_LOG_RETENTION_DAYS") && error.contains(bad));
        }
    }
}
