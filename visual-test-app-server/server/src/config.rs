use aws_sdk_s3::config::{RequestChecksumCalculation, ResponseChecksumValidation};
use std::env;
use std::fmt;
use std::net::SocketAddr;
use thiserror::Error;

pub const SUPABASE_SESSION_POOLER_PORT: u16 = 5432;
pub const SUPABASE_FORCE_PATH_STYLE: bool = true;

#[derive(Clone)]
pub struct Config {
    pub server_addr: SocketAddr,
    pub database_url: String,
    pub supabase: SupabaseConfig,
}

impl fmt::Debug for Config {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Config")
            .field("server_addr", &self.server_addr)
            .field("database_url", &"<redacted>")
            .field("supabase", &self.supabase)
            .finish()
    }
}

#[derive(Clone)]
pub struct SupabaseConfig {
    pub s3_endpoint: String,
    pub s3_region: String,
    pub s3_bucket: String,
    pub s3_access_key_id: String,
    pub s3_secret_access_key: String,
    pub force_path_style: bool,
    pub postgres_session_pooler_port: u16,
}

impl fmt::Debug for SupabaseConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SupabaseConfig")
            .field("s3_endpoint", &self.s3_endpoint)
            .field("s3_region", &self.s3_region)
            .field("s3_bucket", &self.s3_bucket)
            .field("s3_access_key_id", &"<redacted>")
            .field("s3_secret_access_key", &"<redacted>")
            .field("force_path_style", &self.force_path_style)
            .field(
                "postgres_session_pooler_port",
                &self.postgres_session_pooler_port,
            )
            .finish()
    }
}

impl SupabaseConfig {
    pub fn request_checksum_calculation(&self) -> RequestChecksumCalculation {
        RequestChecksumCalculation::WhenRequired
    }

    pub fn response_checksum_validation(&self) -> ResponseChecksumValidation {
        ResponseChecksumValidation::WhenRequired
    }

    pub fn normalized_s3_endpoint(&self) -> String {
        normalize_s3_endpoint(self.s3_endpoint.clone())
    }
}

fn normalize_s3_endpoint(mut endpoint: String) -> String {
    if !endpoint.ends_with('/') {
        endpoint.push('/');
    }
    endpoint
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
    #[error("VISUAL_TEST_APP_SERVER_ADDR is not a valid socket address: {0}")]
    InvalidAddress(String),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let server_addr = env::var("VISUAL_TEST_APP_SERVER_ADDR")
            .unwrap_or_else(|_| "127.0.0.1:8787".to_string())
            .parse()
            .map_err(|_| {
                ConfigError::InvalidAddress(
                    env::var("VISUAL_TEST_APP_SERVER_ADDR").unwrap_or_default(),
                )
            })?;

        Ok(Self {
            server_addr,
            database_url: required_env("DATABASE_URL")?,
            supabase: SupabaseConfig {
                s3_endpoint: required_env("S3_ENDPOINT")?,
                s3_region: required_env("S3_REGION")?,
                s3_bucket: required_env("S3_BUCKET")?,
                s3_access_key_id: required_env("S3_ACCESS_KEY_ID")?,
                s3_secret_access_key: required_env("S3_SECRET_ACCESS_KEY")?,
                force_path_style: SUPABASE_FORCE_PATH_STYLE,
                postgres_session_pooler_port: SUPABASE_SESSION_POOLER_PORT,
            },
        })
    }
}

fn required_env(name: &'static str) -> Result<String, ConfigError> {
    match env::var(name) {
        Ok(value) if !value.is_empty() => Ok(value),
        _ => Err(ConfigError::Missing(name)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, SupabaseConfig, normalize_s3_endpoint};

    #[test]
    fn supabase_endpoint_is_normalized_for_the_s3_gateway_path() {
        assert_eq!(
            normalize_s3_endpoint("https://project.supabase.co/storage/v1/s3".to_string()),
            "https://project.supabase.co/storage/v1/s3/"
        );
        assert_eq!(
            normalize_s3_endpoint("https://project.supabase.co/storage/v1/s3/".to_string()),
            "https://project.supabase.co/storage/v1/s3/"
        );
    }

    #[test]
    fn debug_redacts_credentials() {
        let config = Config {
            server_addr: "127.0.0.1:8787".parse().unwrap(),
            database_url: "postgres://user:DATABASE-PASSWORD-VALUE@db.example.com/visual-test"
                .to_string(),
            supabase: SupabaseConfig {
                s3_endpoint: "https://project.supabase.co/storage/v1/s3".to_string(),
                s3_region: "test-region".to_string(),
                s3_bucket: "test-bucket".to_string(),
                s3_access_key_id: "ACCESS-KEY-VALUE".to_string(),
                s3_secret_access_key: "SECRET-KEY-VALUE".to_string(),
                force_path_style: true,
                postgres_session_pooler_port: 5432,
            },
        };

        let debug = format!("{config:?}");
        assert!(debug.contains("<redacted>"));
        for secret in [
            "DATABASE-PASSWORD-VALUE",
            "ACCESS-KEY-VALUE",
            "SECRET-KEY-VALUE",
        ] {
            assert!(!debug.contains(secret), "debug output contains {secret}");
        }
    }
}
