use crate::error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder};
use visual_test_app_api::{ScreenshotSetStatus, ScreenshotSetSummary, StoryResponse, Viewport};

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ScreenshotSetSummaryRow {
    pub id: String,
    pub project_id: String,
    pub branch_id: String,
    pub project: String,
    pub branch: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub viewport_w: i32,
    pub viewport_h: i32,
    pub size_bytes: i64,
    pub story_count: i64,
    pub error_story_count: i64,
    pub status: String,
}

impl ScreenshotSetSummaryRow {
    pub fn into_summary(self) -> AppResult<ScreenshotSetSummary> {
        Ok(ScreenshotSetSummary {
            id: self.id,
            project_id: self.project_id,
            branch_id: self.branch_id,
            project: self.project,
            branch: self.branch,
            name: self.name,
            created_at: self.created_at,
            viewport: Viewport {
                width: nonnegative_i32(self.viewport_w, "viewport width")?,
                height: nonnegative_i32(self.viewport_h, "viewport height")?,
            },
            size_bytes: nonnegative_i64(self.size_bytes, "size bytes")?,
            story_count: nonnegative_i64(self.story_count, "story count")?,
            error_story_count: nonnegative_i64(self.error_story_count, "error story count")?,
            status: screenshot_set_status(&self.status)?,
        })
    }
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct StoryRow {
    pub screenshot_set_id: String,
    pub story_id: String,
    pub title: String,
    pub name: String,
    pub tags_json: String,
    pub story_err: bool,
    pub skip: bool,
    pub byte_size: Option<i64>,
}

impl StoryRow {
    pub fn into_response(self) -> AppResult<StoryResponse> {
        let tags = serde_json::from_str(&self.tags_json)
            .map_err(|_| AppError::internal("Stored story tags are not valid JSON."))?;
        Ok(StoryResponse {
            id: self.story_id,
            title: self.title,
            name: self.name,
            tags,
            story_err: self.story_err,
            skip: self.skip,
            has_image: self.byte_size.is_some(),
            byte_size: self
                .byte_size
                .map(|size| nonnegative_i64(size, "story byte size"))
                .transpose()?,
        })
    }
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct SetStatusAndStoryRow {
    pub status: String,
    pub story_id: Option<String>,
    pub byte_size: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct ReadyScreenshotSetImport {
    pub id: String,
    pub project: String,
    pub branch: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub viewport: Viewport,
    pub size_bytes: u64,
    pub stories: Vec<ReadyStoryImport>,
}

#[derive(Clone, Debug)]
pub struct ReadyStoryImport {
    pub id: String,
    pub title: String,
    pub name: String,
    pub tags: Vec<String>,
    pub story_err: bool,
    pub skip: bool,
    pub byte_size: Option<u64>,
}

pub async fn list_summaries(pool: &PgPool) -> sqlx::Result<Vec<ScreenshotSetSummaryRow>> {
    sqlx::query_as::<_, ScreenshotSetSummaryRow>(
        "SELECT
            s.id,
            s.project_id,
            s.branch_id,
            p.name AS project,
            b.name AS branch,
            s.name,
            s.created_at,
            s.viewport_w,
            s.viewport_h,
            s.size_bytes,
            COUNT(st.story_id) AS story_count,
            COUNT(st.story_id) FILTER (WHERE st.story_err) AS error_story_count,
            s.status
         FROM screenshot_sets s
         JOIN projects p ON p.id = s.project_id
         JOIN branches b ON b.id = s.branch_id
         LEFT JOIN stories st ON st.screenshot_set_id = s.id
         GROUP BY s.id, p.name, b.name
         ORDER BY s.created_at DESC, s.id ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn summary<'e, E>(
    executor: E,
    set_id: &str,
) -> sqlx::Result<Option<ScreenshotSetSummaryRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, ScreenshotSetSummaryRow>(
        "SELECT
            s.id,
            s.project_id,
            s.branch_id,
            p.name AS project,
            b.name AS branch,
            s.name,
            s.created_at,
            s.viewport_w,
            s.viewport_h,
            s.size_bytes,
            COUNT(st.story_id) AS story_count,
            COUNT(st.story_id) FILTER (WHERE st.story_err) AS error_story_count,
            s.status
         FROM screenshot_sets s
         JOIN projects p ON p.id = s.project_id
         JOIN branches b ON b.id = s.branch_id
         LEFT JOIN stories st ON st.screenshot_set_id = s.id
         WHERE s.id = $1
         GROUP BY s.id, p.name, b.name",
    )
    .bind(set_id)
    .fetch_optional(executor)
    .await
}

pub async fn list_stories<'e, E>(executor: E, set_id: &str) -> sqlx::Result<Vec<StoryRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, StoryRow>(
        "SELECT screenshot_set_id, story_id, title, name, tags_json, story_err, skip, byte_size
         FROM stories
         WHERE screenshot_set_id = $1
         ORDER BY story_id ASC",
    )
    .bind(set_id)
    .fetch_all(executor)
    .await
}

pub async fn import_ready_in_tx(
    connection: &mut PgConnection,
    import: &ReadyScreenshotSetImport,
) -> sqlx::Result<()> {
    let project_id =
        crate::db::project::ensure(connection, &import.project, import.created_at).await?;
    let branch_id =
        crate::db::branch::ensure(connection, &project_id, &import.branch, import.created_at)
            .await?;
    let viewport_w = encode_i32(import.viewport.width.into())?;
    let viewport_h = encode_i32(import.viewport.height.into())?;
    let size_bytes = encode_i64(import.size_bytes)?;
    sqlx::query(
        "INSERT INTO screenshot_sets
            (id, project_id, branch_id, name, created_at, viewport_w, viewport_h, size_bytes, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'ready')",
    )
    .bind(&import.id)
    .bind(&project_id)
    .bind(&branch_id)
    .bind(&import.name)
    .bind(import.created_at)
    .bind(viewport_w)
    .bind(viewport_h)
    .bind(size_bytes)
    .execute(&mut *connection)
    .await?;

    let mut stories = Vec::with_capacity(import.stories.len());
    for story in &import.stories {
        let tags_json = serde_json::to_string(&story.tags)
            .map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
        let byte_size = story.byte_size.map(encode_i64).transpose()?;
        stories.push((story, tags_json, byte_size));
    }
    for chunk in stories.chunks(500) {
        let mut builder = QueryBuilder::<Postgres>::new(
            "INSERT INTO stories
                (screenshot_set_id, story_id, title, name, tags_json, story_err, skip, byte_size) ",
        );
        builder.push_values(chunk.iter(), |mut row, (story, tags_json, byte_size)| {
            row.push_bind(import.id.as_str())
                .push_bind(story.id.as_str())
                .push_bind(story.title.as_str())
                .push_bind(story.name.as_str())
                .push_bind(tags_json.as_str())
                .push_bind(story.story_err)
                .push_bind(story.skip)
                .push_bind(*byte_size);
        });
        builder.build().execute(&mut *connection).await?;
    }

    Ok(())
}

fn encode_i32(value: u64) -> sqlx::Result<i32> {
    i32::try_from(value).map_err(|error| sqlx::Error::Encode(Box::new(error)))
}

fn encode_i64(value: u64) -> sqlx::Result<i64> {
    i64::try_from(value).map_err(|error| sqlx::Error::Encode(Box::new(error)))
}

pub async fn set_status_and_story<'e, E>(
    executor: E,
    set_id: &str,
    story_id: &str,
) -> sqlx::Result<Option<SetStatusAndStoryRow>>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, SetStatusAndStoryRow>(
        "SELECT s.status, st.story_id, st.byte_size
         FROM screenshot_sets s
         LEFT JOIN stories st
           ON st.screenshot_set_id = s.id AND st.story_id = $2
         WHERE s.id = $1",
    )
    .bind(set_id)
    .bind(story_id)
    .fetch_optional(executor)
    .await
}

pub async fn exists<'e, E>(executor: E, set_id: &str) -> sqlx::Result<bool>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM screenshot_sets WHERE id = $1)")
        .bind(set_id)
        .fetch_one(executor)
        .await
}

pub async fn delete_in_tx(
    connection: &mut PgConnection,
    set_id: &str,
) -> sqlx::Result<Option<(String, String)>> {
    let ids = sqlx::query_as::<_, (String, String)>(
        "SELECT project_id, branch_id FROM screenshot_sets WHERE id = $1",
    )
    .bind(set_id)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((project_id, branch_id)) = ids else {
        return Ok(None);
    };
    sqlx::query("DELETE FROM screenshot_sets WHERE id = $1")
        .bind(set_id)
        .execute(&mut *connection)
        .await?;
    crate::db::branch::delete_if_no_sets(&mut *connection, &branch_id).await?;
    crate::db::project::delete_if_empty(&mut *connection, &project_id).await?;
    Ok(Some((project_id, branch_id)))
}

pub fn screenshot_set_status(status: &str) -> AppResult<ScreenshotSetStatus> {
    match status {
        "uploading" => Ok(ScreenshotSetStatus::Uploading),
        "ready" => Ok(ScreenshotSetStatus::Ready),
        _ => Err(AppError::internal(
            "The database contains an unknown screenshot set status.",
        )),
    }
}

pub fn nonnegative_i32(value: i32, field: &str) -> AppResult<u32> {
    u32::try_from(value)
        .map_err(|_| AppError::internal(format!("The database contains a negative {field} value.")))
}

pub fn nonnegative_i64(value: i64, field: &str) -> AppResult<u64> {
    u64::try_from(value)
        .map_err(|_| AppError::internal(format!("The database contains a negative {field} value.")))
}
