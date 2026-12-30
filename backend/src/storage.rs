use aws_config::BehaviorVersion;
use aws_sdk_s3::{
    Client, Config,
    config::{Credentials, Region},
    error::DisplayErrorContext,
    operation::head_bucket::HeadBucketError,
};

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
                client
                    .create_bucket()
                    .bucket(bucket)
                    .send()
                    .await
                    .map_err(|e| {
                        format!(
                            "cannot create S3 bucket {bucket}: {}",
                            DisplayErrorContext(e)
                        )
                    })?;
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
}
