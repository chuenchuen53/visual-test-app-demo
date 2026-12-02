use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use std::env;
use visual_test_app_server::config::SupabaseConfig;
use visual_test_app_server::job::spawn_worker;
use visual_test_app_server::state::AppState;
use visual_test_app_server::storage::ObjectStorage;

pub struct TestInfrastructure {
    pub db: PgPool,
    pub storage: ObjectStorage,
}

pub fn database_url() -> Option<String> {
    dotenvy::dotenv().ok();
    env::var("DATABASE_URL")
        .ok()
        .filter(|value| !value.is_empty())
}

pub fn supabase_config() -> Option<SupabaseConfig> {
    dotenvy::dotenv().ok();
    Some(SupabaseConfig {
        s3_endpoint: env::var("S3_ENDPOINT")
            .ok()
            .filter(|value| !value.is_empty())?,
        s3_region: env::var("S3_REGION")
            .ok()
            .filter(|value| !value.is_empty())?,
        s3_bucket: env::var("S3_BUCKET")
            .ok()
            .filter(|value| !value.is_empty())?,
        s3_access_key_id: env::var("S3_ACCESS_KEY_ID")
            .ok()
            .filter(|value| !value.is_empty())?,
        s3_secret_access_key: env::var("S3_SECRET_ACCESS_KEY")
            .ok()
            .filter(|value| !value.is_empty())?,
        force_path_style: visual_test_app_server::config::SUPABASE_FORCE_PATH_STYLE,
        postgres_session_pooler_port: visual_test_app_server::config::SUPABASE_SESSION_POOLER_PORT,
    })
}

pub async fn database() -> Option<PgPool> {
    let database_url = database_url()?;
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&database_url)
        .await
        .expect("DATABASE_URL is present but the test database could not be reached");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("test database migrations failed");
    Some(pool)
}

pub async fn infrastructure() -> Option<TestInfrastructure> {
    let db = database().await?;
    let storage = ObjectStorage::new(&supabase_config()?);
    Some(TestInfrastructure { db, storage })
}

pub fn app_state(db: PgPool, storage: ObjectStorage, with_worker: bool) -> AppState {
    let (job_signal, receiver) = tokio::sync::mpsc::channel(16);
    if with_worker {
        spawn_worker(db.clone(), storage.clone(), receiver);
    }
    AppState {
        db,
        storage,
        job_signal,
    }
}

pub fn offline_app_state() -> AppState {
    let db = PgPoolOptions::new()
        .max_connections(1)
        .connect_lazy("postgres://user:password@127.0.0.1:1/postgres")
        .expect("the lazy test database URL is valid");
    let storage = ObjectStorage::new(&SupabaseConfig {
        s3_endpoint: "https://example.invalid/storage/v1/s3".to_string(),
        s3_region: "test-region".to_string(),
        s3_bucket: "test-bucket".to_string(),
        s3_access_key_id: "test-access-key".to_string(),
        s3_secret_access_key: "test-secret-key".to_string(),
        force_path_style: true,
        postgres_session_pooler_port: 5432,
    });
    app_state(db, storage, false)
}

pub fn png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&[
                color[0].wrapping_add(x as u8),
                color[1].wrapping_add(y as u8),
                color[2],
                color[3],
            ]);
        }
    }
    encode_png(width, height, &data)
}

pub fn solid_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    for _ in 0..width * height {
        data.extend_from_slice(&color);
    }
    encode_png(width, height, &data)
}

fn encode_png(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    let mut output = std::io::Cursor::new(Vec::new());
    image::write_buffer_with_format(
        &mut output,
        data,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("test PNG encoding succeeds");
    output.into_inner()
}

pub fn unique_name(prefix: &str) -> String {
    format!("{prefix}-{}", uuid::Uuid::new_v4().simple())
}
