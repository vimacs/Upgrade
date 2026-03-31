use s3::Bucket;
use s3::creds::Credentials;
use s3::region::Region;

use crate::config::Config;

pub struct StorageClient {
    bucket: Box<Bucket>,
}

impl StorageClient {
    pub fn new(config: &Config) -> Self {
        let region = if let Some(endpoint) = &config.s3_endpoint {
            Region::Custom {
                region: config
                    .s3_region
                    .clone()
                    .unwrap_or_else(|| "us-east-1".into()),
                endpoint: endpoint.clone(),
            }
        } else {
            Region::Custom {
                region: config
                    .s3_region
                    .clone()
                    .unwrap_or_else(|| "us-east-1".into()),
                endpoint: "http://localhost:9000".into(),
            }
        };

        let credentials = Credentials::new(
            config.s3_access_key.as_deref(),
            config.s3_secret_key.as_deref(),
            None,
            None,
            None,
        )
        .expect("Failed to create S3 credentials");

        let bucket_name = config
            .s3_bucket
            .clone()
            .unwrap_or_else(|| "upgrade-uploads".into());

        let bucket = Bucket::new(&bucket_name, region, credentials)
            .expect("Failed to create S3 bucket handle")
            .with_path_style();

        Self { bucket }
    }

    /// Upload bytes to storage, returns the public URL.
    pub async fn upload(
        &self,
        key: &str,
        data: &[u8],
        content_type: &str,
    ) -> Result<String, anyhow::Error> {
        self.bucket
            .put_object_with_content_type(key, data, content_type)
            .await?;

        let url = format!("{}/{}", self.bucket.url(), key);
        Ok(url)
    }

    /// Delete a file from storage.
    pub async fn delete(&self, key: &str) -> Result<(), anyhow::Error> {
        self.bucket.delete_object(key).await?;
        Ok(())
    }
}
