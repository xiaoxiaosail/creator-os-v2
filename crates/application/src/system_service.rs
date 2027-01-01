//! System-domain application service: settings, logs, audit, notifications, bootstrap
//! and database status/migration summaries (docs/17 §5.1、§5.5; docs/02 SYS-002/SYS-004/CORE-004).
//!
//! Orchestration goes through the domain ports; SQL belongs to the SQLite adapter.
//! This service owns input validation, audit entry assembly and trace propagation.

use domain::port::{
    AuditLogRepository, MigrationRepository, NotificationRepository, SystemLogRepository,
    SystemSettingsRepository,
};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult};
use shared::system::{
    is_sensitive_setting_key, AuditLogEntry, BootstrapPayload, DatabaseStatus, MigrationEntry,
    NotificationEntry, SettingEntry, SettingsUpdateInput, SystemLogEntry,
};
use shared::trace::TraceId;

/// Application service aggregating the system-domain repositories behind their ports.
pub struct SystemService<S, L, A, N, M> {
    settings: S,
    logs: L,
    audits: A,
    notifications: N,
    migrations: M,
}

impl<S, L, A, N, M> SystemService<S, L, A, N, M>
where
    S: SystemSettingsRepository,
    L: SystemLogRepository,
    A: AuditLogRepository,
    N: NotificationRepository,
    M: MigrationRepository,
{
    pub fn new(settings: S, logs: L, audits: A, notifications: N, migrations: M) -> Self {
        Self {
            settings,
            logs,
            audits,
            notifications,
            migrations,
        }
    }

    /// Reads all non-sensitive stored settings.
    pub async fn settings_get(&self) -> Result<Vec<SettingEntry>, AppError> {
        self.settings.list().await
    }

    /// Upserts a batch of settings and records one audit entry.
    ///
    /// Credential-bearing keys are rejected before persistence (docs/16 §3.2、§4.1);
    /// secrets live in the secure credential store and are never stored here plaintext.
    pub async fn settings_update(
        &self,
        input: SettingsUpdateInput,
        trace_id: &TraceId,
    ) -> Result<Vec<SettingEntry>, AppError> {
        validate_settings_input(&input, trace_id)?;

        let after_snapshot =
            serde_json::to_value(&input.settings).unwrap_or(serde_json::Value::Null);
        let audit = AuditEntry::new(
            ActorType::User,
            "system.setting.update",
            "system_setting",
            OperationStatus::Success,
            None,
            Some(after_snapshot),
        )
        .with_trace_id(trace_id.as_str());

        self.settings.update(&input.settings, &audit).await?;
        self.settings.list().await
    }

    /// Lists system logs, optionally filtered by level (docs/16 §9.2).
    pub async fn system_log_list(
        &self,
        page: PageRequest,
        level: Option<String>,
        trace_id: &TraceId,
    ) -> Result<PageResult<SystemLogEntry>, AppError> {
        let validated = page.validated(trace_id)?;
        self.logs.list(level.as_deref(), &validated).await
    }

    /// Lists audit records, optionally filtered by resource type / action type.
    pub async fn audit_log_list(
        &self,
        page: PageRequest,
        resource_type: Option<String>,
        action_type: Option<String>,
        trace_id: &TraceId,
    ) -> Result<PageResult<AuditLogEntry>, AppError> {
        let validated = page.validated(trace_id)?;
        self.audits
            .list(resource_type.as_deref(), action_type.as_deref(), &validated)
            .await
    }

    /// Bootstrap summary for the shell (docs/17 §5.1). NAS / health / index
    /// reconciliation stays backgrounded and is reported by the health card.
    pub async fn app_bootstrap(&self, app_version: String) -> Result<BootstrapPayload, AppError> {
        let database = self.migrations.database_status().await?;
        let unread_notification_count = self.notifications.unread_count().await?;
        Ok(BootstrapPayload {
            app_version,
            database,
            unread_notification_count,
            background_checks_deferred: true,
        })
    }

    /// Read-only database status summary (no absolute file path leaves the backend).
    pub async fn database_status_get(&self) -> Result<DatabaseStatus, AppError> {
        self.migrations.database_status().await
    }

    /// Lists recorded migrations (docs/17 §5.5 `database_migration_list`).
    pub async fn database_migration_list(
        &self,
        page: PageRequest,
        trace_id: &TraceId,
    ) -> Result<PageResult<MigrationEntry>, AppError> {
        let validated = page.validated(trace_id)?;
        self.migrations.list(&validated).await
    }

    /// Lists notifications; `only_unread` filters to unread records when true.
    pub async fn notification_list(
        &self,
        page: PageRequest,
        only_unread: bool,
        trace_id: &TraceId,
    ) -> Result<PageResult<NotificationEntry>, AppError> {
        let validated = page.validated(trace_id)?;
        self.notifications.list(only_unread, &validated).await
    }

    /// Marks one notification as read.
    pub async fn notification_mark_read(
        &self,
        id: String,
        trace_id: &TraceId,
    ) -> Result<(), AppError> {
        if id.trim().is_empty() {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "notification id 不能为空",
                Some(serde_json::json!({ "field": "id" })),
                trace_id.clone(),
            ));
        }
        self.notifications.mark_read(&id).await
    }

    /// Marks every unread notification as read; returns the number affected.
    pub async fn notification_mark_all_read(&self) -> Result<u32, AppError> {
        self.notifications.mark_all_read().await
    }
}

/// Validates the settings update payload: non-empty batch, non-empty keys, and no
/// credential-bearing key (docs/16 §3.2).
fn validate_settings_input(
    input: &SettingsUpdateInput,
    trace_id: &TraceId,
) -> Result<(), AppError> {
    if input.settings.is_empty() {
        return Err(AppError::new(
            ErrorCode::VALIDATION_FAILED,
            "settings 不能为空",
            Some(serde_json::json!({ "field": "settings" })),
            trace_id.clone(),
        ));
    }

    for item in &input.settings {
        if item.key.trim().is_empty() {
            return Err(AppError::new(
                ErrorCode::SETTING_INVALID,
                "设置项 key 不能为空",
                Some(serde_json::json!({ "field": "key" })),
                trace_id.clone(),
            ));
        }
        if is_sensitive_setting_key(&item.key) {
            return Err(AppError::new(
                ErrorCode::SETTING_INVALID,
                "凭据类设置不得写入普通配置表，请使用凭据存储",
                Some(serde_json::json!({ "field": "key", "key": item.key })),
                trace_id.clone(),
            ));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::pagination::PageRequest;

    #[test]
    fn rejects_empty_batch() {
        let input = SettingsUpdateInput { settings: vec![] };
        let trace = TraceId::generate();
        let err = validate_settings_input(&input, &trace).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }

    #[test]
    fn rejects_sensitive_key() {
        let input = SettingsUpdateInput {
            settings: vec![shared::system::SettingUpdateItem {
                key: "providers.openai.api_key".to_string(),
                value: serde_json::json!("sk-forged"),
            }],
        };
        let trace = TraceId::generate();
        let err = validate_settings_input(&input, &trace).expect_err("must reject");
        assert_eq!(err.code, "SETTING_INVALID");
    }

    #[test]
    fn accepts_plain_setting() {
        let input = SettingsUpdateInput {
            settings: vec![shared::system::SettingUpdateItem {
                key: "ui.theme".to_string(),
                value: serde_json::json!("dark"),
            }],
        };
        let trace = TraceId::generate();
        validate_settings_input(&input, &trace).expect("plain setting accepted");
    }

    #[test]
    fn page_request_validation_is_delegated() {
        let trace = TraceId::generate();
        let req = PageRequest {
            page: Some(0),
            page_size: None,
            sort_by: None,
            sort_order: None,
        };
        assert!(req.validated(&trace).is_err());
    }
}
