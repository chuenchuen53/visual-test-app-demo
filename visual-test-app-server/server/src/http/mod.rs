pub mod catalog;
pub mod comparisons;
pub mod extractors;
pub mod reviews;
pub mod screenshot_sets;

use crate::error::not_found_fallback;
use crate::state::AppState;
use axum::extract::DefaultBodyLimit;
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Json;
use axum::routing::{delete, get, post, put};
use axum::{Router, http::StatusCode};
use visual_test_app_api::HealthResponse;

const SMALL_JSON_LIMIT: usize = 1024 * 1024;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/catalog", get(catalog::catalog))
        .route(
            "/screenshot-sets/{id}",
            get(screenshot_sets::get).delete(screenshot_sets::delete_set),
        )
        .route(
            "/screenshot-sets/{id}/images/{story_id}",
            get(screenshot_sets::get_image),
        )
        .route("/branches/{id}", delete(screenshot_sets::delete_branch))
        .route("/projects/{id}", delete(screenshot_sets::delete_project))
        .route(
            "/comparisons",
            post(comparisons::create).layer(DefaultBodyLimit::max(SMALL_JSON_LIMIT)),
        )
        .route(
            "/comparisons/{id}",
            get(comparisons::get).delete(comparisons::delete_comparison),
        )
        .route(
            "/comparisons/{id}/diff-images/{story_id}",
            get(comparisons::get_diff_image),
        )
        .route(
            "/comparisons/{id}/reviews/{story_id}",
            put(reviews::put_review)
                .layer(DefaultBodyLimit::max(SMALL_JSON_LIMIT))
                .delete(reviews::delete_review),
        )
        .fallback(not_found_fallback)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(axum::middleware::from_fn(log_request))
        .with_state(state)
}

async fn log_request(request: Request, next: Next) -> axum::response::Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let started = std::time::Instant::now();
    let response = next.run(request).await;
    tracing::info!(
        %method,
        %path,
        status = response.status().as_u16(),
        elapsed_ms = started.elapsed().as_millis(),
        "http request"
    );
    response
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

async fn method_not_allowed() -> crate::error::AppError {
    crate::error::AppError::with_status(
        StatusCode::METHOD_NOT_ALLOWED,
        "The method is not allowed for this resource.",
    )
}
