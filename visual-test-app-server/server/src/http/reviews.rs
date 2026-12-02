use crate::db;
use crate::error::{AppError, AppResult};
use crate::http::extractors::JsonBody;
use crate::state::AppState;
use crate::validation;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use sqlx::PgConnection;
use visual_test_app_api::{ComparisonStatus, Review, SaveReviewRequest};

pub async fn put_review(
    State(state): State<AppState>,
    Path((comparison_id, story_id)): Path<(String, String)>,
    JsonBody(request): JsonBody<SaveReviewRequest>,
) -> AppResult<Json<Review>> {
    let comment = validation::comment(&request.comment)?;
    let mut transaction = state.db.begin().await?;
    validate_review_target(&mut transaction, &comparison_id, &story_id).await?;
    let review = db::review::upsert(
        &mut transaction,
        &comparison_id,
        &story_id,
        request.rejected,
        &comment,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(review))
}

pub async fn delete_review(
    State(state): State<AppState>,
    Path((comparison_id, story_id)): Path<(String, String)>,
) -> AppResult<StatusCode> {
    let mut transaction = state.db.begin().await?;
    validate_review_target(&mut transaction, &comparison_id, &story_id).await?;
    db::review::delete(&mut transaction, &comparison_id, &story_id).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn validate_review_target(
    connection: &mut PgConnection,
    comparison_id: &str,
    story_id: &str,
) -> AppResult<()> {
    let comparison = db::comparison::comparison_row_for_update(&mut *connection, comparison_id)
        .await?
        .ok_or_else(|| AppError::not_found("The comparison was not found."))?;
    if db::comparison::comparison_status(&comparison.status)? != ComparisonStatus::Ready {
        return Err(AppError::conflict(
            "Cannot review a comparison that is not ready.",
        ));
    }
    let kind = db::comparison::item_kind(&mut *connection, comparison_id, story_id)
        .await?
        .ok_or_else(|| AppError::not_found("The story is not an item of the comparison."))?;
    if !db::comparison::story_kind(&kind)?.reviewable() {
        return Err(AppError::conflict(
            "Cannot review a same or skip comparison item.",
        ));
    }
    Ok(())
}
