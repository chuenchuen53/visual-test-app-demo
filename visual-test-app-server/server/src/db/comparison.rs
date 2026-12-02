use crate::db::screenshot_set::{StoryRow, nonnegative_i32, nonnegative_i64};
use crate::error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;
use visual_test_app_api::{
    ComparisonCounts, ComparisonItem, ComparisonStatus, ComparisonSummary, Review, ReviewCounts,
    StoryKind, Viewport,
};
use visual_test_app_engine::{StoryDescriptor, classify_story_sets};

pub const COMPARISON_THRESHOLD: f64 = visual_test_app_engine::COMPARE_THRESHOLD;

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ComparisonRow {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub ref_set_id: String,
    pub ref_branch_name: String,
    pub ref_set_name: String,
    pub test_set_id: String,
    pub test_branch_name: String,
    pub test_set_name: String,
    pub viewport_w: i32,
    pub viewport_h: i32,
    pub threshold: f64,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ComparisonSummaryRow {
    pub id: String,
    pub project_id: String,
    pub project: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub status: String,
    pub error: Option<String>,
    pub ref_branch_name: String,
    pub ref_set_id: String,
    pub ref_set_name: String,
    pub test_branch_name: String,
    pub test_set_id: String,
    pub test_set_name: String,
    pub viewport_w: i32,
    pub viewport_h: i32,
    pub threshold: f64,
    pub same_count: i64,
    pub added_count: i64,
    pub removed_count: i64,
    pub diff_count: i64,
    pub skip_count: i64,
    pub reviewable_count: i64,
    pub reviewed_count: i64,
    pub rejected_count: i64,
    pub ref_set_exists: bool,
    pub test_set_exists: bool,
}

impl ComparisonSummaryRow {
    pub fn into_summary(self) -> AppResult<ComparisonSummary> {
        let status = comparison_status(&self.status)?;
        let ready = status == ComparisonStatus::Ready;
        let counts = if ready {
            ComparisonCounts {
                same: nonnegative_i64(self.same_count, "same count")?,
                added: nonnegative_i64(self.added_count, "added count")?,
                removed: nonnegative_i64(self.removed_count, "removed count")?,
                diff: nonnegative_i64(self.diff_count, "diff count")?,
                skip: nonnegative_i64(self.skip_count, "skip count")?,
            }
        } else {
            ComparisonCounts::default()
        };
        let review = if ready {
            ReviewCounts {
                reviewable: nonnegative_i64(self.reviewable_count, "reviewable count")?,
                reviewed: nonnegative_i64(self.reviewed_count, "reviewed count")?,
                rejected: nonnegative_i64(self.rejected_count, "rejected count")?,
            }
        } else {
            ReviewCounts::default()
        };

        Ok(ComparisonSummary {
            id: self.id,
            project_id: self.project_id,
            project: self.project,
            name: self.name,
            created_at: self.created_at,
            finished_at: self.finished_at,
            status,
            error: if status == ComparisonStatus::Failed {
                self.error
            } else {
                None
            },
            ref_branch: self.ref_branch_name,
            ref_set_id: self.ref_set_id,
            ref_set_name: self.ref_set_name,
            test_branch: self.test_branch_name,
            test_set_id: self.test_set_id,
            test_set_name: self.test_set_name,
            viewport: Viewport {
                width: nonnegative_i32(self.viewport_w, "viewport width")?,
                height: nonnegative_i32(self.viewport_h, "viewport height")?,
            },
            counts,
            review,
            ref_set_missing: !self.ref_set_exists,
            test_set_missing: !self.test_set_exists,
        })
    }
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ComparisonItemRow {
    pub comparison_id: String,
    pub story_id: String,
    pub title: String,
    pub name: String,
    pub tags_json: String,
    pub kind: String,
    pub rejected: Option<bool>,
    pub comment: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl ComparisonItemRow {
    pub fn into_item(self) -> AppResult<ComparisonItem> {
        let kind = story_kind(&self.kind)?;
        let tags = serde_json::from_str(&self.tags_json)
            .map_err(|_| AppError::internal("Stored comparison item tags are not valid JSON."))?;
        let review = match (
            kind.reviewable(),
            self.rejected,
            self.comment,
            self.updated_at,
        ) {
            (true, Some(rejected), Some(comment), Some(updated_at)) => Some(Review {
                rejected,
                comment,
                updated_at,
            }),
            _ => None,
        };
        Ok(ComparisonItem {
            story_id: self.story_id,
            title: self.title,
            name: self.name,
            tags,
            kind,
            review,
        })
    }
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ComparisonSourceSetRow {
    pub id: String,
    pub project_id: String,
    pub branch_name: String,
    pub name: String,
    pub viewport_w: i32,
    pub viewport_h: i32,
    pub status: String,
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ComparisonStatusAndItemRow {
    pub status: String,
    pub kind: Option<String>,
}

pub struct ItemKindUpdate {
    pub story_id: String,
    pub kind: StoryKind,
}

pub enum CompleteComparisonResult {
    Ready,
    Cancelled,
}

pub async fn list_summaries(pool: &PgPool) -> sqlx::Result<Vec<ComparisonSummaryRow>> {
    sqlx::query_as::<_, ComparisonSummaryRow>(
        "SELECT
            c.id,
            c.project_id,
            p.name AS project,
            c.name,
            c.created_at,
            c.finished_at,
            c.status,
            c.error,
            c.ref_branch_name,
            c.ref_set_id,
            c.ref_set_name,
            c.test_branch_name,
            c.test_set_id,
            c.test_set_name,
            c.viewport_w,
            c.viewport_h,
            c.threshold,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'same') AS same_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'added') AS added_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'removed') AS removed_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'diff') AS diff_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'skip') AS skip_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind IN ('diff', 'added', 'removed')) AS reviewable_count,
            COUNT(r.story_id) FILTER (WHERE ci.kind IN ('diff', 'added', 'removed')) AS reviewed_count,
            COUNT(r.story_id) FILTER (WHERE r.rejected AND ci.kind IN ('diff', 'added', 'removed')) AS rejected_count,
            EXISTS(SELECT 1 FROM screenshot_sets s WHERE s.id = c.ref_set_id) AS ref_set_exists,
            EXISTS(SELECT 1 FROM screenshot_sets s WHERE s.id = c.test_set_id) AS test_set_exists
         FROM comparisons c
         JOIN projects p ON p.id = c.project_id
         LEFT JOIN comparison_items ci ON ci.comparison_id = c.id
         LEFT JOIN reviews r
           ON r.comparison_id = ci.comparison_id AND r.story_id = ci.story_id
         GROUP BY c.id, p.name
         ORDER BY c.created_at DESC, c.id ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn summary<'e, E>(
    executor: E,
    comparison_id: &str,
) -> sqlx::Result<Option<ComparisonSummaryRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, ComparisonSummaryRow>(
        "SELECT
            c.id,
            c.project_id,
            p.name AS project,
            c.name,
            c.created_at,
            c.finished_at,
            c.status,
            c.error,
            c.ref_branch_name,
            c.ref_set_id,
            c.ref_set_name,
            c.test_branch_name,
            c.test_set_id,
            c.test_set_name,
            c.viewport_w,
            c.viewport_h,
            c.threshold,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'same') AS same_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'added') AS added_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'removed') AS removed_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'diff') AS diff_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind = 'skip') AS skip_count,
            COUNT(ci.story_id) FILTER (WHERE ci.kind IN ('diff', 'added', 'removed')) AS reviewable_count,
            COUNT(r.story_id) FILTER (WHERE ci.kind IN ('diff', 'added', 'removed')) AS reviewed_count,
            COUNT(r.story_id) FILTER (WHERE r.rejected AND ci.kind IN ('diff', 'added', 'removed')) AS rejected_count,
            EXISTS(SELECT 1 FROM screenshot_sets s WHERE s.id = c.ref_set_id) AS ref_set_exists,
            EXISTS(SELECT 1 FROM screenshot_sets s WHERE s.id = c.test_set_id) AS test_set_exists
         FROM comparisons c
         JOIN projects p ON p.id = c.project_id
         LEFT JOIN comparison_items ci ON ci.comparison_id = c.id
         LEFT JOIN reviews r
           ON r.comparison_id = ci.comparison_id AND r.story_id = ci.story_id
         WHERE c.id = $1
         GROUP BY c.id, p.name",
    )
    .bind(comparison_id)
    .fetch_optional(executor)
    .await
}

pub async fn source_set<'e, E>(
    executor: E,
    set_id: &str,
) -> sqlx::Result<Option<ComparisonSourceSetRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, ComparisonSourceSetRow>(
        "SELECT s.id, s.project_id, b.name AS branch_name, s.name, s.viewport_w, s.viewport_h, s.status
         FROM screenshot_sets s
         JOIN branches b ON b.id = s.branch_id
         WHERE s.id = $1",
    )
    .bind(set_id)
    .fetch_optional(executor)
    .await
}

pub async fn create_in_tx(
    connection: &mut PgConnection,
    name: &str,
    reference_set: &ComparisonSourceSetRow,
    test_set: &ComparisonSourceSetRow,
    reference_stories: &[StoryRow],
    test_stories: &[StoryRow],
) -> sqlx::Result<String> {
    let comparison_id = Uuid::new_v4().to_string();
    let created_at = Utc::now();
    sqlx::query(
        "INSERT INTO comparisons
            (id, project_id, name, created_at, finished_at,
             ref_set_id, ref_branch_name, ref_set_name,
             test_set_id, test_branch_name, test_set_name,
             viewport_w, viewport_h, threshold, status, error)
         VALUES
            ($1, $2, $3, $4, NULL, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'queued', NULL)",
    )
    .bind(&comparison_id)
    .bind(&test_set.project_id)
    .bind(name)
    .bind(created_at)
    .bind(&reference_set.id)
    .bind(&reference_set.branch_name)
    .bind(&reference_set.name)
    .bind(&test_set.id)
    .bind(&test_set.branch_name)
    .bind(&test_set.name)
    .bind(test_set.viewport_w)
    .bind(test_set.viewport_h)
    .bind(COMPARISON_THRESHOLD)
    .execute(&mut *connection)
    .await?;

    let reference_descriptors: Vec<StoryDescriptor> = reference_stories
        .iter()
        .map(|story| {
            StoryDescriptor::new(
                story.story_id.clone(),
                story.skip,
                story.byte_size.is_some(),
            )
        })
        .collect();
    let test_descriptors: Vec<StoryDescriptor> = test_stories
        .iter()
        .map(|story| {
            StoryDescriptor::new(
                story.story_id.clone(),
                story.skip,
                story.byte_size.is_some(),
            )
        })
        .collect();
    let plan = classify_story_sets(&reference_descriptors, &test_descriptors);
    let mut initial_kinds: HashMap<String, StoryKind> = HashMap::new();
    for story_id in plan.added {
        initial_kinds.insert(story_id, StoryKind::Added);
    }
    for story_id in plan.removed {
        initial_kinds.insert(story_id, StoryKind::Removed);
    }
    for story_id in plan.skip {
        initial_kinds.insert(story_id, StoryKind::Skip);
    }
    for story_id in plan.same.into_iter().chain(plan.compare) {
        initial_kinds.insert(story_id, StoryKind::Same);
    }

    let mut merged = BTreeMap::new();
    for story in reference_stories.iter().chain(test_stories.iter()) {
        merged.insert(story.story_id.clone(), story.clone());
    }
    let mut items = Vec::with_capacity(merged.len());
    for story in merged.into_values() {
        let Some(kind) = initial_kinds.get(&story.story_id).copied() else {
            continue;
        };
        items.push((story, kind));
    }

    for chunk in items.chunks(500) {
        let mut builder = QueryBuilder::<Postgres>::new(
            "INSERT INTO comparison_items
                (comparison_id, story_id, title, name, tags_json, kind) ",
        );
        builder.push_values(chunk.iter(), |mut row, (story, kind)| {
            row.push_bind(comparison_id.as_str())
                .push_bind(story.story_id.as_str())
                .push_bind(story.title.as_str())
                .push_bind(story.name.as_str())
                .push_bind(story.tags_json.as_str())
                .push_bind(kind.as_str());
        });
        builder.build().execute(&mut *connection).await?;
    }

    Ok(comparison_id)
}

pub async fn list_items<'e, E>(
    executor: E,
    comparison_id: &str,
) -> sqlx::Result<Vec<ComparisonItemRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, ComparisonItemRow>(
        "SELECT
            ci.comparison_id,
            ci.story_id,
            ci.title,
            ci.name,
            ci.tags_json,
            ci.kind,
            r.rejected,
            r.comment,
            r.updated_at
         FROM comparison_items ci
         LEFT JOIN reviews r
           ON r.comparison_id = ci.comparison_id AND r.story_id = ci.story_id
         WHERE ci.comparison_id = $1
         ORDER BY ci.story_id ASC",
    )
    .bind(comparison_id)
    .fetch_all(executor)
    .await
}

pub async fn comparison_row<'e, E>(
    executor: E,
    comparison_id: &str,
) -> sqlx::Result<Option<ComparisonRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, ComparisonRow>(
        "SELECT id, project_id, name, created_at, finished_at,
                ref_set_id, ref_branch_name, ref_set_name,
                test_set_id, test_branch_name, test_set_name,
                viewport_w, viewport_h, threshold, status, error
         FROM comparisons
         WHERE id = $1",
    )
    .bind(comparison_id)
    .fetch_optional(executor)
    .await
}

pub async fn comparison_row_for_update<'e, E>(
    executor: E,
    comparison_id: &str,
) -> sqlx::Result<Option<ComparisonRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, ComparisonRow>(
        "SELECT id, project_id, name, created_at, finished_at,
                ref_set_id, ref_branch_name, ref_set_name,
                test_set_id, test_branch_name, test_set_name,
                viewport_w, viewport_h, threshold, status, error
         FROM comparisons
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(comparison_id)
    .fetch_optional(executor)
    .await
}

pub async fn comparison_status_and_item<'e, E>(
    executor: E,
    comparison_id: &str,
    story_id: &str,
) -> sqlx::Result<Option<ComparisonStatusAndItemRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, ComparisonStatusAndItemRow>(
        "SELECT c.status, ci.kind
         FROM comparisons c
         LEFT JOIN comparison_items ci
           ON ci.comparison_id = c.id AND ci.story_id = $2
         WHERE c.id = $1",
    )
    .bind(comparison_id)
    .bind(story_id)
    .fetch_optional(executor)
    .await
}

pub async fn item_kind<'e, E>(
    executor: E,
    comparison_id: &str,
    story_id: &str,
) -> sqlx::Result<Option<String>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_scalar::<_, String>(
        "SELECT kind FROM comparison_items WHERE comparison_id = $1 AND story_id = $2",
    )
    .bind(comparison_id)
    .bind(story_id)
    .fetch_optional(executor)
    .await
}

pub async fn delete_in_tx(
    connection: &mut PgConnection,
    comparison_id: &str,
) -> sqlx::Result<bool> {
    let project_id = sqlx::query_scalar::<_, String>(
        "DELETE FROM comparisons WHERE id = $1 RETURNING project_id",
    )
    .bind(comparison_id)
    .fetch_optional(&mut *connection)
    .await?;
    if let Some(project_id) = project_id {
        crate::db::project::delete_if_empty(connection, &project_id).await?;
        Ok(true)
    } else {
        Ok(false)
    }
}

pub async fn requeue_running(pool: &PgPool) -> sqlx::Result<u64> {
    let result = sqlx::query("UPDATE comparisons SET status = 'queued' WHERE status = 'running'")
        .execute(pool)
        .await?;
    Ok(result.rows_affected())
}

pub async fn claim_next_queued(pool: &PgPool) -> sqlx::Result<Option<ComparisonRow>> {
    let mut transaction = pool.begin().await?;
    let row = sqlx::query_as::<_, ComparisonRow>(
        "SELECT id, project_id, name, created_at, finished_at,
                ref_set_id, ref_branch_name, ref_set_name,
                test_set_id, test_branch_name, test_set_name,
                viewport_w, viewport_h, threshold, status, error
         FROM comparisons
         WHERE status = 'queued'
         ORDER BY created_at ASC, id ASC
         LIMIT 1
         FOR UPDATE",
    )
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(mut row) = row else {
        transaction.commit().await?;
        return Ok(None);
    };
    let updated = sqlx::query(
        "UPDATE comparisons SET status = 'running' WHERE id = $1 AND status = 'queued'",
    )
    .bind(&row.id)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    transaction.commit().await?;
    if updated == 1 {
        row.status = "running".to_string();
        Ok(Some(row))
    } else {
        Ok(None)
    }
}

pub async fn mark_ready(
    pool: &PgPool,
    comparison_id: &str,
    updates: &[ItemKindUpdate],
) -> sqlx::Result<CompleteComparisonResult> {
    let mut transaction = pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE comparisons
         SET status = 'ready', finished_at = $2, error = NULL
         WHERE id = $1 AND status = 'running'",
    )
    .bind(comparison_id)
    .bind(Utc::now())
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if updated == 0 {
        transaction.rollback().await?;
        return Ok(CompleteComparisonResult::Cancelled);
    }

    if !updates.is_empty() {
        let story_ids: Vec<&str> = updates
            .iter()
            .map(|update| update.story_id.as_str())
            .collect();
        let kinds: Vec<&str> = updates.iter().map(|update| update.kind.as_str()).collect();
        sqlx::query(
            "UPDATE comparison_items AS ci
             SET kind = batch.kind
             FROM UNNEST($2::text[], $3::text[]) AS batch(story_id, kind)
             WHERE ci.comparison_id = $1
               AND ci.story_id = batch.story_id",
        )
        .bind(comparison_id)
        .bind(story_ids)
        .bind(kinds)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(CompleteComparisonResult::Ready)
}

pub async fn mark_failed(pool: &PgPool, comparison_id: &str, message: &str) -> sqlx::Result<bool> {
    let mut transaction = pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE comparisons
         SET status = 'failed', finished_at = $2, error = $3
         WHERE id = $1 AND status IN ('queued', 'running')",
    )
    .bind(comparison_id)
    .bind(Utc::now())
    .bind(message)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if updated == 0 {
        transaction.rollback().await?;
        return Ok(false);
    }
    sqlx::query("DELETE FROM comparison_items WHERE comparison_id = $1")
        .bind(comparison_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(true)
}

pub fn comparison_status(status: &str) -> AppResult<ComparisonStatus> {
    match status {
        "queued" => Ok(ComparisonStatus::Queued),
        "running" => Ok(ComparisonStatus::Running),
        "ready" => Ok(ComparisonStatus::Ready),
        "failed" => Ok(ComparisonStatus::Failed),
        _ => Err(AppError::internal(
            "The database contains an unknown comparison status.",
        )),
    }
}

pub fn story_kind(kind: &str) -> AppResult<StoryKind> {
    match kind {
        "same" => Ok(StoryKind::Same),
        "added" => Ok(StoryKind::Added),
        "removed" => Ok(StoryKind::Removed),
        "diff" => Ok(StoryKind::Diff),
        "skip" => Ok(StoryKind::Skip),
        _ => Err(AppError::internal(
            "The database contains an unknown comparison item kind.",
        )),
    }
}
