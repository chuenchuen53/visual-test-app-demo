use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct BranchRow {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list(pool: &PgPool) -> sqlx::Result<Vec<BranchRow>> {
    sqlx::query_as::<_, BranchRow>(
        "SELECT id, project_id, name, created_at FROM branches ORDER BY name ASC, id ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn ensure(
    connection: &mut PgConnection,
    project_id: &str,
    name: &str,
    created_at: DateTime<Utc>,
) -> sqlx::Result<String> {
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO branches (id, project_id, name, created_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (project_id, name) DO NOTHING",
    )
    .bind(&id)
    .bind(project_id)
    .bind(name)
    .bind(created_at)
    .execute(&mut *connection)
    .await?;
    sqlx::query_scalar::<_, String>("SELECT id FROM branches WHERE project_id = $1 AND name = $2")
        .bind(project_id)
        .bind(name)
        .fetch_one(&mut *connection)
        .await
}

pub async fn delete_if_no_sets(connection: &mut PgConnection, branch_id: &str) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM branches b
         WHERE b.id = $1
           AND NOT EXISTS (SELECT 1 FROM screenshot_sets s WHERE s.branch_id = b.id)",
    )
    .bind(branch_id)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn delete_in_tx(
    connection: &mut PgConnection,
    branch_id: &str,
) -> sqlx::Result<Option<(String, Vec<String>)>> {
    let project_id =
        sqlx::query_scalar::<_, String>("SELECT project_id FROM branches WHERE id = $1")
            .bind(branch_id)
            .fetch_optional(&mut *connection)
            .await?;
    let Some(project_id) = project_id else {
        return Ok(None);
    };
    let set_ids: Vec<String> = sqlx::query_scalar::<_, String>(
        "SELECT id FROM screenshot_sets WHERE branch_id = $1 ORDER BY id ASC",
    )
    .bind(branch_id)
    .fetch_all(&mut *connection)
    .await?;

    sqlx::query("DELETE FROM screenshot_sets WHERE branch_id = $1")
        .bind(branch_id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM branches WHERE id = $1")
        .bind(branch_id)
        .execute(&mut *connection)
        .await?;
    crate::db::project::delete_if_empty(connection, &project_id).await?;

    Ok(Some((project_id, set_ids)))
}
