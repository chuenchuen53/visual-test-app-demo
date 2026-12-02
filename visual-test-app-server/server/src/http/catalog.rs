use crate::db;
use crate::error::AppResult;
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use std::collections::HashMap;
use visual_test_app_api::{CatalogBranch, CatalogProject, CatalogResponse};

pub async fn catalog(State(state): State<AppState>) -> AppResult<Json<CatalogResponse>> {
    let projects = db::project::list(&state.db).await?;
    let branches = db::branch::list(&state.db).await?;
    let screenshot_sets = db::screenshot_set::list_summaries(&state.db)
        .await?
        .into_iter()
        .map(|row| row.into_summary())
        .collect::<AppResult<Vec<_>>>()?;
    let comparisons = db::comparison::list_summaries(&state.db)
        .await?
        .into_iter()
        .map(|row| row.into_summary())
        .collect::<AppResult<Vec<_>>>()?;

    let mut branches_by_project: HashMap<String, Vec<CatalogBranch>> = HashMap::new();
    for branch in branches {
        branches_by_project
            .entry(branch.project_id.clone())
            .or_default()
            .push(CatalogBranch {
                id: branch.id,
                name: branch.name,
                created_at: branch.created_at,
            });
    }
    let projects = projects
        .into_iter()
        .map(|project| CatalogProject {
            branches: branches_by_project.remove(&project.id).unwrap_or_default(),
            id: project.id,
            name: project.name,
            created_at: project.created_at,
        })
        .collect();

    Ok(Json(CatalogResponse {
        projects,
        screenshot_sets,
        comparisons,
    }))
}
