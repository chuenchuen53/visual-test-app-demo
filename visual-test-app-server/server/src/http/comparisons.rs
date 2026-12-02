use crate::db;
use crate::error::{AppError, AppResult};
use crate::http::extractors::JsonBody;
use crate::http::screenshot_sets::{delete_prefix_best_effort, png_response, storage_error};
use crate::state::AppState;
use crate::storage::{comparison_prefix, diff_key};
use crate::validation;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use visual_test_app_api::{ComparisonDetail, ComparisonStatus, CreateComparisonRequest, StoryKind};

pub async fn create(
    State(state): State<AppState>,
    JsonBody(request): JsonBody<CreateComparisonRequest>,
) -> AppResult<(StatusCode, Json<visual_test_app_api::ComparisonSummary>)> {
    let name = validation::label(&request.name, "name")?;
    let ref_set_id = required_id(&request.ref_set_id, "refSetId")?;
    let test_set_id = required_id(&request.test_set_id, "testSetId")?;
    if ref_set_id == test_set_id {
        return Err(AppError::conflict(
            "Cannot compare a screenshot set with itself.",
        ));
    }

    let mut transaction = state.db.begin().await?;
    let reference_set = db::comparison::source_set(&mut *transaction, &ref_set_id)
        .await?
        .ok_or_else(|| AppError::not_found("The reference screenshot set was not found."))?;
    let test_set = db::comparison::source_set(&mut *transaction, &test_set_id)
        .await?
        .ok_or_else(|| AppError::not_found("The test screenshot set was not found."))?;
    if reference_set.status != "ready" {
        return Err(AppError::conflict(
            "The reference screenshot set is not ready.",
        ));
    }
    if test_set.status != "ready" {
        return Err(AppError::conflict("The test screenshot set is not ready."));
    }
    if reference_set.project_id != test_set.project_id {
        return Err(AppError::conflict(
            "Cannot compare screenshot sets from different projects.",
        ));
    }

    let reference_stories =
        db::screenshot_set::list_stories(&mut *transaction, &ref_set_id).await?;
    let test_stories = db::screenshot_set::list_stories(&mut *transaction, &test_set_id).await?;
    let comparison_id = db::comparison::create_in_tx(
        &mut transaction,
        &name,
        &reference_set,
        &test_set,
        &reference_stories,
        &test_stories,
    )
    .await?;
    transaction.commit().await?;

    if let Err(error) = state.job_signal.try_send(()) {
        tracing::debug!(%error, "comparison worker signal was already full or closed");
    }
    let summary = db::comparison::summary(&state.db, &comparison_id)
        .await?
        .ok_or_else(|| AppError::internal("The newly created comparison could not be read."))?
        .into_summary()?;
    Ok((StatusCode::ACCEPTED, Json(summary)))
}

pub async fn get(
    State(state): State<AppState>,
    Path(comparison_id): Path<String>,
) -> AppResult<Json<ComparisonDetail>> {
    let summary = db::comparison::summary(&state.db, &comparison_id)
        .await?
        .ok_or_else(|| AppError::not_found("The comparison was not found."))?
        .into_summary()?;
    let items = if summary.status == ComparisonStatus::Ready {
        Some(
            db::comparison::list_items(&state.db, &comparison_id)
                .await?
                .into_iter()
                .map(|item| item.into_item())
                .collect::<AppResult<Vec<_>>>()?,
        )
    } else {
        None
    };
    Ok(Json(ComparisonDetail { summary, items }))
}

pub async fn get_diff_image(
    State(state): State<AppState>,
    Path((comparison_id, story_id)): Path<(String, String)>,
) -> AppResult<Response> {
    let row = db::comparison::comparison_status_and_item(&state.db, &comparison_id, &story_id)
        .await?
        .ok_or_else(|| AppError::not_found("The comparison was not found."))?;
    if db::comparison::comparison_status(&row.status)? != ComparisonStatus::Ready {
        return Err(AppError::not_found("The diff image was not found."));
    }
    let Some(kind) = row.kind.as_deref() else {
        return Err(AppError::not_found("The diff image was not found."));
    };
    if db::comparison::story_kind(kind)? != StoryKind::Diff {
        return Err(AppError::not_found("The diff image was not found."));
    }
    let bytes = state
        .storage
        .get(&diff_key(&comparison_id, &story_id))
        .await
        .map_err(storage_error)?
        .ok_or_else(|| AppError::not_found("The diff image was not found."))?;
    Ok(png_response(bytes))
}

pub async fn delete_comparison(
    State(state): State<AppState>,
    Path(comparison_id): Path<String>,
) -> AppResult<StatusCode> {
    let mut transaction = state.db.begin().await?;
    if !db::comparison::delete_in_tx(&mut transaction, &comparison_id).await? {
        return Err(AppError::not_found("The comparison was not found."));
    }
    transaction.commit().await?;
    delete_prefix_best_effort(&state, comparison_prefix(&comparison_id)).await;
    Ok(StatusCode::NO_CONTENT)
}

fn required_id(value: &str, field: &str) -> AppResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request(format!("{field} must not be empty.")));
    }
    Ok(trimmed.to_string())
}
