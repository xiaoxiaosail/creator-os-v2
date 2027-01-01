//! Backup / restore commands (composition root side).
//!
//! Command handlers only resolve the service from [`AppState`] and delegate to the
//! application service; validation, audit, snapshot mechanics and SQL live below.
//! Commands: `backup_create`, `backup_list`, `restore_preview`, `restore_execute`
//! (docs/17 §5.5; docs/04 §11、V1.2.15).

use tauri::State;

use shared::backup::{
    BackupCreateInput, BackupCreateResult, BackupRecordEntry, RestoreExecuteResult,
    RestorePreviewResult,
};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult};
use shared::trace::TraceId;

use crate::state::{AppBackupService, AppState};

/// Resolves the initialized backup/restore service from Tauri state.
fn backup_service<'a>(state: &'a State<'_, AppState>) -> Result<&'a AppBackupService, AppError> {
    state
        .backup_service
        .as_deref()
        .ok_or_else(|| AppError::from_code(ErrorCode::INTERNAL_ERROR, TraceId::generate()))
}

/// Creates a manual backup of the database snapshot and file assets (`backup_create`).
#[tauri::command]
pub async fn backup_create(
    state: State<'_, AppState>,
    input: BackupCreateInput,
) -> Result<BackupCreateResult, AppError> {
    let trace_id = TraceId::generate();
    backup_service(&state)?
        .backup_create(input, &trace_id)
        .await
}

/// Lists backup history, newest first (`backup_list`).
#[tauri::command]
pub async fn backup_list(
    state: State<'_, AppState>,
    page: PageRequest,
) -> Result<PageResult<BackupRecordEntry>, AppError> {
    let trace_id = TraceId::generate();
    backup_service(&state)?.backup_list(page, &trace_id).await
}

/// Pre-restore preview: objects to be replaced plus risk notes (`restore_preview`).
#[tauri::command]
pub async fn restore_preview(
    state: State<'_, AppState>,
    backup_id: String,
) -> Result<RestorePreviewResult, AppError> {
    let trace_id = TraceId::generate();
    backup_service(&state)?
        .restore_preview(&backup_id, &trace_id)
        .await
}

/// Executes a verified restore; a pre-restore backup of the current state is created
/// first (`restore_execute`).
#[tauri::command]
pub async fn restore_execute(
    state: State<'_, AppState>,
    backup_id: String,
) -> Result<RestoreExecuteResult, AppError> {
    let trace_id = TraceId::generate();
    backup_service(&state)?
        .restore_execute(&backup_id, &trace_id)
        .await
}
