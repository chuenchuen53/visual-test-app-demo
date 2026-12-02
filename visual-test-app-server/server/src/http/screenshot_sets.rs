use crate::db;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::storage::{screenshot_key, screenshot_set_prefix};
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Json, body::Bytes};
use sqlx::PgPool;
use visual_test_app_api::{ScreenshotSetDetail, ScreenshotSetStatus};

pub async fn get(
    State(state): State<AppState>,
    Path(set_id): Path<String>,
) -> AppResult<Json<ScreenshotSetDetail>> {
    let detail = load_detail(&state.db, &set_id)
        .await?
        .ok_or_else(|| AppError::not_found("The screenshot set was not found."))?;
    Ok(Json(detail))
}

pub async fn get_image(
    State(state): State<AppState>,
    Path((set_id, story_id)): Path<(String, String)>,
) -> AppResult<Response> {
    let row = db::screenshot_set::set_status_and_story(&state.db, &set_id, &story_id)
        .await?
        .ok_or_else(|| AppError::not_found("The screenshot set was not found."))?;
    if row.story_id.is_none() || row.byte_size.is_none() {
        return Err(AppError::not_found("The image was not found."));
    }
    if db::screenshot_set::screenshot_set_status(&row.status)? != ScreenshotSetStatus::Ready {
        return Err(AppError::not_found("The image was not found."));
    }
    let bytes = state
        .storage
        .get(&screenshot_key(&set_id, &story_id))
        .await
        .map_err(storage_error)?
        .ok_or_else(|| AppError::not_found("The image was not found."))?;
    Ok(png_response(bytes))
}

pub async fn delete_set(
    State(state): State<AppState>,
    Path(set_id): Path<String>,
) -> AppResult<StatusCode> {
    let mut transaction = state.db.begin().await?;
    let deleted = db::screenshot_set::delete_in_tx(&mut transaction, &set_id).await?;
    if deleted.is_none() {
        return Err(AppError::not_found("The screenshot set was not found."));
    }
    transaction.commit().await?;
    delete_prefix_best_effort(&state, screenshot_set_prefix(&set_id)).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_branch(
    State(state): State<AppState>,
    Path(branch_id): Path<String>,
) -> AppResult<StatusCode> {
    let mut transaction = state.db.begin().await?;
    let deleted = db::branch::delete_in_tx(&mut transaction, &branch_id).await?;
    let Some((_project_id, set_ids)) = deleted else {
        return Err(AppError::not_found("The branch was not found."));
    };
    transaction.commit().await?;
    for set_id in set_ids {
        delete_prefix_best_effort(&state, screenshot_set_prefix(&set_id)).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_project(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
) -> AppResult<StatusCode> {
    let mut transaction = state.db.begin().await?;
    let deleted = db::project::delete_in_tx(&mut transaction, &project_id).await?;
    let Some((set_ids, comparison_ids)) = deleted else {
        return Err(AppError::not_found("The project was not found."));
    };
    transaction.commit().await?;
    for set_id in set_ids {
        delete_prefix_best_effort(&state, screenshot_set_prefix(&set_id)).await;
    }
    for comparison_id in comparison_ids {
        delete_prefix_best_effort(&state, crate::storage::comparison_prefix(&comparison_id)).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn load_detail(pool: &PgPool, set_id: &str) -> AppResult<Option<ScreenshotSetDetail>> {
    let Some(summary) = db::screenshot_set::summary(pool, set_id).await? else {
        return Ok(None);
    };
    let stories = db::screenshot_set::list_stories(pool, set_id)
        .await?
        .into_iter()
        .map(|story| story.into_response())
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Some(ScreenshotSetDetail {
        summary: summary.into_summary()?,
        stories,
    }))
}

pub(crate) fn png_response(bytes: Bytes) -> Response {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=31536000, immutable"),
            ),
        ],
        bytes,
    )
        .into_response()
}

pub fn storage_error(error: crate::storage::StorageError) -> AppError {
    tracing::error!(%error, "object storage operation failed");
    AppError::bad_gateway("Supabase storage is unreachable or rejected the request.")
}

pub(crate) async fn delete_prefix_best_effort(state: &AppState, prefix: String) {
    if let Err(error) = state.storage.delete_prefix(&prefix).await {
        tracing::error!(%error, %prefix, "failed to delete object storage prefix");
    }
}
