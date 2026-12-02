use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list(pool: &PgPool) -> sqlx::Result<Vec<ProjectRow>> {
    sqlx::query_as::<_, ProjectRow>(
        "SELECT id, name, created_at FROM projects ORDER BY name ASC, id ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn ensure(
    connection: &mut PgConnection,
    name: &str,
    created_at: DateTime<Utc>,
) -> sqlx::Result<String> {
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO projects (id, name, created_at) VALUES ($1, $2, $3) ON CONFLICT (name) DO NOTHING")
        .bind(&id)
        .bind(name)
        .bind(created_at)
        .execute(&mut *connection)
        .await?;
    sqlx::query_scalar::<_, String>("SELECT id FROM projects WHERE name = $1")
        .bind(name)
        .fetch_one(&mut *connection)
        .await
}

pub async fn delete_if_empty(connection: &mut PgConnection, project_id: &str) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM projects p
         WHERE p.id = $1
           AND NOT EXISTS (SELECT 1 FROM branches b WHERE b.project_id = p.id)
           AND NOT EXISTS (SELECT 1 FROM comparisons c WHERE c.project_id = p.id)",
    )
    .bind(project_id)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn exists(connection: &mut PgConnection, project_id: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM projects WHERE id = $1)")
        .bind(project_id)
        .fetch_one(connection)
        .await
}

pub async fn delete_in_tx(
    connection: &mut PgConnection,
    project_id: &str,
) -> sqlx::Result<Option<(Vec<String>, Vec<String>)>> {
    if !exists(&mut *connection, project_id).await? {
        return Ok(None);
    }
    let set_ids: Vec<String> = sqlx::query_scalar::<_, String>(
        "SELECT id FROM screenshot_sets WHERE project_id = $1 ORDER BY id ASC",
    )
    .bind(project_id)
    .fetch_all(&mut *connection)
    .await?;
    let comparison_ids: Vec<String> = sqlx::query_scalar::<_, String>(
        "SELECT id FROM comparisons WHERE project_id = $1 ORDER BY id ASC",
    )
    .bind(project_id)
    .fetch_all(&mut *connection)
    .await?;

    sqlx::query("DELETE FROM comparisons WHERE project_id = $1")
        .bind(project_id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM screenshot_sets WHERE project_id = $1")
        .bind(project_id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM branches WHERE project_id = $1")
        .bind(project_id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM projects WHERE id = $1")
        .bind(project_id)
        .execute(&mut *connection)
        .await?;

    Ok(Some((set_ids, comparison_ids)))
}
