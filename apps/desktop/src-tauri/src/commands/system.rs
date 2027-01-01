//! System-domain commands (composition root side).
//!
//! Command handlers only resolve the service from [`AppState`] and delegate to the
//! application service; validation, audit and SQL live in the layers below.

use serde::Serialize;
use specta::Type;
use tauri::State;

use shared::error::{AppError, ErrorCode};
use shared::pagination::PageRequest;
use shared::system::{
    AuditLogEntry, BootstrapPayload, DatabaseStatus, MigrationEntry, NotificationEntry,
    SettingEntry, SettingsUpdateInput, SystemLogEntry,
};
use shared::trace::TraceId;

use crate::health::HealthPayload;
use crate::state::{AppState, AppSystemService};

/// Payload returned by the scaffold `app_ping` command.
#[derive(Debug, Clone, Serialize, Type)]
pub struct PongPayload {
    pub message: String,
    pub trace_id: String,
}

/// Temporary scaffold command proving the Rust → tauri-specta → frontend path.
#[tauri::command]
pub fn app_ping() -> Result<PongPayload, AppError> {
    let trace_id = TraceId::generate();
    Ok(PongPayload {
        message: "pong".to_string(),
        trace_id: trace_id.into_string(),
    })
}

/// Resolves the initialized system service from Tauri state.
fn service<'a>(state: &'a State<'_, AppState>) -> Result<&'a AppSystemService, AppError> {
    state
        .service
        .as_deref()
        .ok_or_else(|| AppError::from_code(ErrorCode::INTERNAL_ERROR, TraceId::generate()))
}

/// Reads all stored non-sensitive settings (`settings_get`).
#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> Result<Vec<SettingEntry>, AppError> {
    service(&state)?.settings_get().await
}

/// Upserts a batch of settings and records one audit entry (`settings_update`).
#[tauri::command]
pub async fn settings_update(
    state: State<'_, AppState>,
    settings: SettingsUpdateInput,
) -> Result<Vec<SettingEntry>, AppError> {
    let trace_id = TraceId::generate();
    service(&state)?.settings_update(settings, &trace_id).await
}

/// Lists system logs, optionally filtered by level (`system_log_list`).
#[tauri::command]
pub async fn system_log_list(
    state: State<'_, AppState>,
    page: PageRequest,
    level: Option<String>,
) -> Result<shared::pagination::PageResult<SystemLogEntry>, AppError> {
    let trace_id = TraceId::generate();
    service(&state)?
        .system_log_list(page, level, &trace_id)
        .await
}

/// Lists audit records, optionally filtered by resource/action type (`audit_log_list`).
#[tauri::command]
pub async fn audit_log_list(
    state: State<'_, AppState>,
    page: PageRequest,
    resource_type: Option<String>,
    action_type: Option<String>,
) -> Result<shared::pagination::PageResult<AuditLogEntry>, AppError> {
    let trace_id = TraceId::generate();
    service(&state)?
        .audit_log_list(page, resource_type, action_type, &trace_id)
        .await
}

/// Bootstrap summary for the shell (`app_bootstrap`). Backgrounded NAS/health/index
/// checks are deferred to the later health card.
#[tauri::command]
pub async fn app_bootstrap(state: State<'_, AppState>) -> Result<BootstrapPayload, AppError> {
    service(&state)?
        .app_bootstrap(env!("CARGO_PKG_VERSION").to_string())
        .await
}

/// Read-only database status summary (`database_status_get`); no file path is exposed.
#[tauri::command]
pub async fn database_status_get(state: State<'_, AppState>) -> Result<DatabaseStatus, AppError> {
    service(&state)?.database_status_get().await
}

/// Lists recorded migrations (`database_migration_list`).
#[tauri::command]
pub async fn database_migration_list(
    state: State<'_, AppState>,
    page: PageRequest,
) -> Result<shared::pagination::PageResult<MigrationEntry>, AppError> {
    let trace_id = TraceId::generate();
    service(&state)?
        .database_migration_list(page, &trace_id)
        .await
}

/// Lists notifications; `only_unread` filters to unread records when true.
#[tauri::command]
pub async fn notification_list(
    state: State<'_, AppState>,
    page: PageRequest,
    only_unread: Option<bool>,
) -> Result<shared::pagination::PageResult<NotificationEntry>, AppError> {
    let trace_id = TraceId::generate();
    service(&state)?
        .notification_list(page, only_unread.unwrap_or(false), &trace_id)
        .await
}

/// Marks one notification as read (`notification_mark_read`).
#[tauri::command]
pub async fn notification_mark_read(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    let trace_id = TraceId::generate();
    service(&state)?.notification_mark_read(id, &trace_id).await
}

/// Marks every unread notification as read (`notification_mark_all_read`).
#[tauri::command]
pub async fn notification_mark_all_read(state: State<'_, AppState>) -> Result<u32, AppError> {
    service(&state)?.notification_mark_all_read().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_ping_returns_pong_with_trace_id() {
        let result = app_ping().expect("ping should succeed");
        assert_eq!(result.message, "pong");
        assert!(!result.trace_id.is_empty());
    }
}

/// Returns the fixed 5-item health snapshot (`app_health_get`; docs/17 §5.1).
///
/// P0 contract: only `db` is probed for real; `nas` / `background_jobs` / `mcp` /
/// `ai_provider` report `disabled` with a reason — unimplemented checks are never
/// reported as healthy (docs/06 §13.4, W1-06 non-goals).
#[tauri::command]
pub async fn app_health_get(state: State<'_, AppState>) -> Result<HealthPayload, AppError> {
    let trace_id = TraceId::generate();
    let health = state.health.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::INTERNAL_ERROR,
            "健康检查服务尚未初始化",
            None,
            trace_id.clone(),
        )
    })?;
    health.snapshot().await
}
