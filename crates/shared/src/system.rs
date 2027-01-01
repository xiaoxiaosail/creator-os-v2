//! System-domain DTOs and setting-key rules (docs/17 §5.1、§5.5; docs/04 §5.14; docs/16 §3.2).
//!
//! These contracts are business-free IO-free shapes shared by the application service,
//! the SQLite repository adapter and the Tauri command layer. No infrastructure types
//! leak into this module.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Substrings that mark a setting key as credential-bearing (docs/16 §3.2、§4.1).
/// Such keys must never be persisted as plaintext in `system_settings`; the
/// credential store (secure storage) owns them and only references are kept.
const SENSITIVE_SETTING_KEYS: &[&str] = &[
    "api_key",
    "apikey",
    "api-key",
    "secret",
    "token",
    "access_token",
    "refresh_token",
    "password",
    "passwd",
    "credential",
    "credentials",
    "secure_storage_ref",
    "connection_string",
    "conn_string",
    "authorization",
    "x-api-key",
];

/// Returns true when the setting key identifies a credential-bearing value that must
/// not be stored in plaintext. Matching is case-insensitive and substring-based so
/// nested keys such as `providers.openai.api_key` are covered conservatively.
pub fn is_sensitive_setting_key(key: &str) -> bool {
    let lower = key.to_lowercase();
    SENSITIVE_SETTING_KEYS
        .iter()
        .any(|sensitive| lower.contains(sensitive))
}

/// One stored system setting entry (`system_settings`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct SettingEntry {
    /// Setting key, dot-separated namespace.
    pub key: String,
    /// JSON value; values behind sensitive keys are redacted before persistence/read.
    #[specta(type = specta_typescript::Unknown)]
    pub value: serde_json::Value,
    /// Last update time, UTC ISO-8601.
    pub updated_at: String,
}

/// One key/value pair submitted to `settings_update`.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SettingUpdateItem {
    pub key: String,
    #[specta(type = specta_typescript::Unknown)]
    pub value: serde_json::Value,
}

/// Payload for the `settings_update` command: a batch of upserted settings.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SettingsUpdateInput {
    pub settings: Vec<SettingUpdateItem>,
}

/// A row from `system_logs` (docs/04 §5.14, docs/16 §9.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct SystemLogEntry {
    pub id: String,
    pub log_level: String,
    pub module_name: String,
    pub event_code: String,
    pub message: String,
    #[specta(type = specta_typescript::Unknown)]
    pub context: Option<serde_json::Value>,
    pub created_at: String,
}

/// A row from `audit_logs` (docs/04 §5.14, docs/16 §9.1). Snapshots are redacted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct AuditLogEntry {
    pub id: String,
    pub actor_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_id: Option<String>,
    pub action_type: String,
    pub resource_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Unknown)]
    pub before_snapshot: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Unknown)]
    pub after_snapshot: Option<serde_json::Value>,
    pub operation_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    pub created_at: String,
}

/// A row from `notifications` (docs/04 V1.2 §notifications, PRD CORE-004).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct NotificationEntry {
    pub id: String,
    pub notification_type: String,
    pub title: String,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_object_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_object_id: Option<String>,
    /// Read timestamp, UTC ISO-8601; `None` means unread.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_at: Option<String>,
    pub created_at: String,
}

/// A row from `database_migrations` (docs/04 §5.14, V1.2.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct MigrationEntry {
    pub version: u32,
    pub name: String,
    pub checksum: String,
    pub applied_at: String,
    pub execution_status: String,
    pub execution_duration_ms: u32,
    pub app_version: String,
    pub database_engine: String,
}

/// Read-only database status summary (docs/17 §5.5 `database_status_get`).
///
/// Security: no absolute database file path is returned to the frontend
/// (docs/16 §3.1, W1-04 非目标).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct DatabaseStatus {
    pub engine: String,
    pub reachable: bool,
    /// Latest successfully applied migration version; 0 when no migration applied yet.
    pub schema_version: u32,
    pub migration_count: u32,
    /// Migrations recorded as failed in `database_migrations`.
    pub failed_migrations: u32,
}

/// Payload for `app_bootstrap` (docs/17 §5.1).
///
/// Bootstrap returns only the system-level summary required to render the shell.
/// NAS / health-check / index reconciliation are backgrounded and reported by the
/// later health card (docs/06 §17.2); platform list and recent access belong to the
/// account/content domain cards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct BootstrapPayload {
    pub app_version: String,
    pub database: DatabaseStatus,
    pub unread_notification_count: u32,
    /// Records that bootstrap did not block on backgrounded NAS/health/index checks.
    pub background_checks_deferred: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_keys_are_detected() {
        assert!(is_sensitive_setting_key("api_key"));
        assert!(is_sensitive_setting_key("providers.openai.api_key"));
        assert!(is_sensitive_setting_key("refresh_token"));
        assert!(is_sensitive_setting_key("db.connection_string"));
        assert!(is_sensitive_setting_key("credential"));
    }

    #[test]
    fn non_sensitive_keys_are_allowed() {
        assert!(!is_sensitive_setting_key("ui.theme"));
        assert!(!is_sensitive_setting_key("log.level"));
        assert!(!is_sensitive_setting_key("notification.polling_enabled"));
        assert!(!is_sensitive_setting_key("editor.auto_save"));
    }

    #[test]
    fn setting_entry_optional_fields_are_omitted_when_absent() {
        let entry = NotificationEntry {
            id: "n-1".to_string(),
            notification_type: "task_completed".to_string(),
            title: "任务完成".to_string(),
            body: "文案已生成".to_string(),
            related_object_type: None,
            related_object_id: None,
            read_at: None,
            created_at: "2027-01-01T00:00:00Z".to_string(),
        };
        let value = serde_json::to_value(&entry).expect("serialize");
        assert!(value.get("related_object_type").is_none());
        assert!(value.get("related_object_id").is_none());
        assert!(value.get("read_at").is_none());
    }
}
