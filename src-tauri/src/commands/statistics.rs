use tauri::State;

use crate::commands::db_lock::lock_db;
use crate::db::Db;
use crate::error::CommandError;
use crate::models::{ProjectStatistics, WorkspaceStatistics};
use crate::services::statistics_service;

#[tauri::command]
pub fn get_workspace_statistics(
    db: State<'_, Db>,
) -> Result<WorkspaceStatistics, CommandError> {
    let connection = lock_db(&db)?;
    Ok(statistics_service::get_workspace_statistics(&connection)?)
}

#[tauri::command]
pub fn get_project_statistics(
    db: State<'_, Db>,
    project_id: String,
) -> Result<ProjectStatistics, CommandError> {
    let connection = lock_db(&db)?;
    Ok(statistics_service::get_project_statistics(
        &connection,
        &project_id,
    )?)
}
