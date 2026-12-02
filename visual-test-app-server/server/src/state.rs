use crate::storage::ObjectStorage;
use sqlx::PgPool;
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub storage: ObjectStorage,
    pub job_signal: mpsc::Sender<()>,
}
