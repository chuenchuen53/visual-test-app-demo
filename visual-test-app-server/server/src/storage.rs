use crate::config::SupabaseConfig;
use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
use aws_sdk_s3::error::SdkError;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::types::{Delete, ObjectIdentifier};
use bytes::Bytes;
use thiserror::Error;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const DELETE_CHUNK_SIZE: usize = 1_000;

#[derive(Clone)]
pub struct ObjectStorage {
    client: aws_sdk_s3::Client,
    bucket: String,
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct StorageError(String);

impl StorageError {
    fn operation(operation: &str, error: impl std::fmt::Display) -> Self {
        Self(format!("{operation}: {error}"))
    }
}

impl ObjectStorage {
    pub fn new(config: &SupabaseConfig) -> Self {
        let credentials = Credentials::new(
            &config.s3_access_key_id,
            &config.s3_secret_access_key,
            None,
            None,
            "visual-test-app-server",
        );
        let sdk_config = aws_sdk_s3::Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new(config.s3_region.clone()))
            .endpoint_url(config.normalized_s3_endpoint())
            .credentials_provider(credentials)
            .force_path_style(config.force_path_style)
            .request_checksum_calculation(config.request_checksum_calculation())
            .response_checksum_validation(config.response_checksum_validation())
            .build();

        Self {
            client: aws_sdk_s3::Client::from_conf(sdk_config),
            bucket: config.s3_bucket.clone(),
        }
    }

    pub async fn put_png(&self, key: &str, bytes: Bytes) -> Result<(), StorageError> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type("image/png")
            .body(ByteStream::from(bytes))
            .send()
            .await
            .map_err(|error| StorageError::operation("put object", error))?;
        Ok(())
    }

    pub async fn get(&self, key: &str) -> Result<Option<Bytes>, StorageError> {
        let output = match self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            Ok(output) => output,
            Err(error) => {
                if is_no_such_key(&error) {
                    return Ok(None);
                }
                return Err(StorageError::operation("get object", error));
            }
        };
        let bytes = output
            .body
            .collect()
            .await
            .map_err(|error| StorageError::operation("read object body", error))?
            .into_bytes();
        Ok(Some(bytes))
    }

    pub async fn delete_prefix(&self, prefix: &str) -> Result<(), StorageError> {
        let mut continuation_token = None;
        loop {
            let mut request = self
                .client
                .list_objects_v2()
                .bucket(&self.bucket)
                .prefix(prefix);
            if let Some(token) = continuation_token.as_deref() {
                request = request.continuation_token(token);
            }
            let output = request
                .send()
                .await
                .map_err(|error| StorageError::operation("list objects", error))?;
            let keys: Vec<String> = output
                .contents()
                .iter()
                .filter_map(|object| object.key().map(str::to_string))
                .collect();
            for chunk in keys.chunks(DELETE_CHUNK_SIZE) {
                let objects = chunk
                    .iter()
                    .map(|key| {
                        ObjectIdentifier::builder()
                            .key(key)
                            .build()
                            .map_err(|error| StorageError::operation("build delete object", error))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if objects.is_empty() {
                    continue;
                }
                let delete = Delete::builder()
                    .set_objects(Some(objects))
                    .quiet(true)
                    .build()
                    .map_err(|error| StorageError::operation("build delete request", error))?;
                let output = self
                    .client
                    .delete_objects()
                    .bucket(&self.bucket)
                    .delete(delete)
                    .send()
                    .await
                    .map_err(|error| StorageError::operation("delete objects", error))?;
                if let Some(error) = partial_delete_error(output.errors()) {
                    return Err(error);
                }
            }

            continuation_token = output.next_continuation_token().map(str::to_string);
            if continuation_token.is_none() {
                return Ok(());
            }
        }
    }
}

fn partial_delete_error(errors: &[aws_sdk_s3::types::Error]) -> Option<StorageError> {
    if errors.is_empty() {
        return None;
    }
    let details = errors
        .iter()
        .take(5)
        .map(|error| {
            format!(
                "{}: {}: {}",
                error.key().unwrap_or("<unknown key>"),
                error.code().unwrap_or("unknown code"),
                error.message().unwrap_or("unknown error")
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let remaining = errors.len().saturating_sub(5);
    let suffix = if remaining == 0 {
        String::new()
    } else {
        format!("; and {remaining} more")
    };
    Some(StorageError::operation(
        "delete objects",
        format!(
            "{} object deletions failed: {details}{suffix}",
            errors.len()
        ),
    ))
}

fn is_no_such_key<R>(
    error: &SdkError<aws_sdk_s3::operation::get_object::GetObjectError, R>,
) -> bool {
    match error {
        SdkError::ServiceError(service_error) => service_error.err().is_no_such_key(),
        _ => false,
    }
}

pub fn screenshot_set_prefix(set_id: &str) -> String {
    format!("screenshot-sets/{set_id}/")
}

pub fn comparison_prefix(comparison_id: &str) -> String {
    format!("comparisons/{comparison_id}/")
}

pub fn screenshot_key(set_id: &str, story_id: &str) -> String {
    format!("{}{story_id}.png", screenshot_set_prefix(set_id))
}

pub fn diff_key(comparison_id: &str, story_id: &str) -> String {
    format!("{}diff/{story_id}.png", comparison_prefix(comparison_id))
}

pub fn has_png_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(PNG_SIGNATURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_keys_are_id_based() {
        assert_eq!(
            screenshot_key("set-1", "components-button--primary"),
            "screenshot-sets/set-1/components-button--primary.png"
        );
        assert_eq!(
            diff_key("comparison-1", "components-button--primary"),
            "comparisons/comparison-1/diff/components-button--primary.png"
        );
    }

    #[test]
    fn png_signature_is_checked() {
        assert!(has_png_signature(b"\x89PNG\r\n\x1a\nrest"));
        assert!(!has_png_signature(b"not a png"));
        assert!(!has_png_signature(b"\x89PNG"));
    }

    #[test]
    fn partial_delete_errors_are_reported() {
        assert!(partial_delete_error(&[]).is_none());

        let errors = [aws_sdk_s3::types::Error::builder()
            .key("comparisons/comparison-1/diff/story-1.png")
            .code("AccessDenied")
            .message("access denied")
            .build()];
        let message = partial_delete_error(&errors).unwrap().to_string();
        assert!(message.contains("delete objects: 1 object deletions failed"));
        assert!(message.contains("comparisons/comparison-1/diff/story-1.png"));
        assert!(message.contains("AccessDenied"));
    }
}
