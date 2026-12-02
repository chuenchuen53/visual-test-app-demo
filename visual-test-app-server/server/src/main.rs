use sqlx::postgres::PgPoolOptions;
use visual_test_app_server::config::Config;
use visual_test_app_server::job::spawn_worker;
use visual_test_app_server::state::AppState;
use visual_test_app_server::storage::ObjectStorage;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "visual_test_app_server=info".into()),
        )
        .init();
    dotenvy::dotenv().ok();

    let config = Config::from_env()?;
    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let requeued = visual_test_app_server::db::comparison::requeue_running(&db).await?;
    if requeued > 0 {
        tracing::info!(requeued, "requeued interrupted comparisons");
    }

    let storage = ObjectStorage::new(&config.supabase);
    let (job_signal, job_receiver) = tokio::sync::mpsc::channel(64);
    spawn_worker(db.clone(), storage.clone(), job_receiver);
    let state = AppState {
        db,
        storage,
        job_signal,
    };

    let listener = tokio::net::TcpListener::bind(config.server_addr).await?;
    tracing::info!(address = %config.server_addr, "visual test app server listening");
    axum::serve(listener, visual_test_app_server::http::router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to listen for shutdown signal");
    }
}
