use chrono::Utc;
use sqlx::PgConnection;
use visual_test_app_api::Review;

pub async fn upsert(
    connection: &mut PgConnection,
    comparison_id: &str,
    story_id: &str,
    rejected: bool,
    comment: &str,
) -> sqlx::Result<Review> {
    let updated_at = Utc::now();
    sqlx::query(
        "INSERT INTO reviews (comparison_id, story_id, rejected, comment, updated_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (comparison_id, story_id)
         DO UPDATE SET rejected = EXCLUDED.rejected,
                       comment = EXCLUDED.comment,
                       updated_at = EXCLUDED.updated_at",
    )
    .bind(comparison_id)
    .bind(story_id)
    .bind(rejected)
    .bind(comment)
    .bind(updated_at)
    .execute(&mut *connection)
    .await?;
    Ok(Review {
        rejected,
        comment: comment.to_string(),
        updated_at,
    })
}

pub async fn delete(
    connection: &mut PgConnection,
    comparison_id: &str,
    story_id: &str,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM reviews WHERE comparison_id = $1 AND story_id = $2")
        .bind(comparison_id)
        .bind(story_id)
        .execute(&mut *connection)
        .await?;
    Ok(())
}
