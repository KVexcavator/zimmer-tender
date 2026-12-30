use std::time::Duration;

use aws_config::BehaviorVersion;
use aws_sdk_s3::{
    Client, Config,
    config::{Credentials, Region},
    error::DisplayErrorContext,
    operation::{create_bucket::CreateBucketError, head_bucket::HeadBucketError},
};

/// Сколько ждать ответа при проверке состояния.
const CHECK_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone)]
pub struct Storage {
    pub client: Client,
    pub bucket: String,
}

impl Storage {
    pub async fn connect(
        endpoint: &str,
        region: &str,
        bucket: &str,
        access_key: &str,
        secret_key: &str,
    ) -> Result<Self, String> {
        let credentials = Credentials::new(access_key, secret_key, None, None, "zimmer-tender");
        let config = aws_config::defaults(BehaviorVersion::latest())
            .region(Region::new(region.to_string()))
            .endpoint_url(endpoint)
            .credentials_provider(credentials)
            .load()
            .await;
        let s3_config = Config::from(&config)
            .to_builder()
            .force_path_style(true)
            .build();
        let client = Client::from_conf(s3_config);

        match client.head_bucket().bucket(bucket).send().await {
            Ok(_) => {}
            Err(error)
                if error
                    .as_service_error()
                    .is_some_and(HeadBucketError::is_not_found) =>
            {
                let created = client.create_bucket().bucket(bucket).send().await;
                if let Err(error) = created
                    // Соседний процесс мог создать бакет между проверкой и созданием.
                    && !error
                        .as_service_error()
                        .is_some_and(CreateBucketError::is_bucket_already_owned_by_you)
                {
                    return Err(format!(
                        "cannot create S3 bucket {bucket}: {}",
                        DisplayErrorContext(error)
                    ));
                }
            }
            Err(error) => {
                return Err(format!(
                    "cannot open S3 bucket {bucket} at {endpoint}: {}",
                    DisplayErrorContext(error)
                ));
            }
        }

        Ok(Self {
            client,
            bucket: bucket.to_string(),
        })
    }

    /// Отвечает ли хранилище и на месте ли бакет. Причина отказа остаётся в выводе контейнера.
    pub async fn is_available(&self) -> bool {
        let check = self.client.head_bucket().bucket(&self.bucket).send();
        match tokio::time::timeout(CHECK_TIMEOUT, check).await {
            Ok(Ok(_)) => true,
            Ok(Err(error)) => {
                tracing::warn!(cause = %DisplayErrorContext(error), "storage check failed");
                false
            }
            Err(_) => {
                tracing::warn!("storage check timed out");
                false
            }
        }
    }
}
