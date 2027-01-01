//! Backup / restore DTOs and frozen value vocabularies.
//!
//! Contracts align to docs/04 §11（备份与恢复机制）、V1.2.15（备份、恢复与文件资产
//! 一致性）、docs/15 §9（备份、恢复与迁移治理）、docs/17 §5.5
//! （`backup_create` / `backup_list` / `restore_preview` / `restore_execute`）。
//!
//! These shapes are business-free and IO-free; no infrastructure type leaks here.
//! `backup_location` stores a logical label only — absolute file paths never leave the
//! backend (docs/16 §3.1).

use serde::{Deserialize, Serialize};
use specta::Type;

// ---- backup_scope（备份范围，docs/04 V1.2.15：数据库 / 文件资产范围）----

/// 数据库与文件资产一并备份。
pub const SCOPE_DATABASE_AND_ASSETS: &str = "database_and_assets";
/// 仅备份数据库快照。
pub const SCOPE_DATABASE_ONLY: &str = "database_only";
/// 仅备份文件资产（不包含数据库快照）。
pub const SCOPE_ASSETS_ONLY: &str = "assets_only";

/// Returns true when `scope` is one of the frozen backup scope values.
pub fn valid_backup_scope(scope: &str) -> bool {
    matches!(
        scope,
        SCOPE_DATABASE_AND_ASSETS | SCOPE_DATABASE_ONLY | SCOPE_ASSETS_ONLY
    )
}

// ---- backup_type（备份类型，docs/04 §11.2 备份策略）----

/// 用户手动触发的备份。
pub const BACKUP_TYPE_MANUAL: &str = "manual";
/// 恢复当前状态前自动创建的前置备份。
pub const BACKUP_TYPE_PRE_RESTORE: &str = "pre_restore";
/// 数据库迁移 / 结构升级前的强制备份。
pub const BACKUP_TYPE_PRE_MIGRATION: &str = "pre_migration";
/// 定时自动备份（由后续 Worker 调度，本卡仅保留枚举值）。
pub const BACKUP_TYPE_SCHEDULED: &str = "scheduled";

// ---- backup_status / restore_status（对齐 0003 表 CHECK 约束）----

pub const STATUS_PENDING: &str = "pending";
pub const STATUS_RUNNING: &str = "running";
pub const STATUS_COMPLETED: &str = "completed";
pub const STATUS_FAILED: &str = "failed";
pub const STATUS_VERIFIED: &str = "verified";

// ---- verification / encryption 状态 ----

/// 完整性校验通过。
pub const VERIFICATION_OK: &str = "ok";
/// 完整性校验失败。
pub const VERIFICATION_FAILED: &str = "failed";
/// 第一阶段不启用备份加密（数据库静态加密列 P2，docs/16 第十二章）；记录明文留存状态。
pub const ENCRYPTION_NONE: &str = "none";

/// One inventoried file asset inside a backup manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct AssetBackupEntry {
    /// Relative path under the storage root, normalized to `/` separators.
    pub relative_path: String,
    #[specta(type = specta_typescript::Number)]
    pub size_bytes: u64,
    pub checksum_sha256: String,
}

/// Consistent database snapshot captured in a backup manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct DbSnapshotEntry {
    /// Snapshot file name inside the backup directory (logical label, not absolute path).
    pub file_name: String,
    #[specta(type = specta_typescript::Number)]
    pub size_bytes: u64,
    pub checksum_sha256: String,
    /// `PRAGMA integrity_check` result captured at backup time (`ok` when clean).
    pub integrity_check: String,
}

/// Backup manifest: database snapshot, asset inventory, versions and retention
/// (docs/04 V1.2.15 第 1/2/3/5 项；docs/15 §9.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct BackupManifest {
    /// Manifest schema version for forward compatibility.
    pub manifest_version: u32,
    /// Creation time, UTC ISO-8601.
    pub created_at: String,
    /// Application version that produced the backup.
    pub app_version: String,
    /// Database schema version (latest successful migration) at backup time.
    pub database_schema_version: u32,
    /// Source database engine label (`sqlite`).
    pub source_database_engine: String,
    /// Backup scope, one of [`valid_backup_scope`] values.
    pub scope: String,
    /// Database snapshot; `None` when scope excludes the database.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database: Option<DbSnapshotEntry>,
    /// Inventoried file assets.
    pub assets: Vec<AssetBackupEntry>,
    /// Non-secret configuration summary snapshot; credential values are never included.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Unknown)]
    pub settings_summary: Option<serde_json::Value>,
    /// Human-readable backup reason recorded alongside the manifest; a free-form
    /// note, never a secret. `None` when the caller did not provide one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Retention deadline, UTC ISO-8601; `None` means keep until manually removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retention_until: Option<String>,
}

/// A row from `backup_records` (docs/04 §5.14, V1.2.8, V1.2.15).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct BackupRecordEntry {
    pub id: String,
    pub backup_type: String,
    /// Logical backup location label; never an absolute filesystem path (docs/16 §3.1).
    pub backup_location: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Number)]
    pub backup_size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
    pub backup_status: String,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_database_engine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database_schema_version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest_reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retention_until: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

/// Insert payload for a new `backup_records` row (status starts `pending`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct NewBackupRecord {
    pub id: String,
    pub backup_type: String,
    pub backup_location: String,
    pub backup_scope: String,
    pub source_database_engine: String,
    pub database_schema_version: u32,
    pub app_version: String,
    pub encryption_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retention_until: Option<String>,
}

/// A row from `restore_records` (docs/04 §5.14, V1.2.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct RestoreRecordEntry {
    pub id: String,
    pub backup_record_id: String,
    /// Backup created automatically before this restore executed (docs/04 §11.5, V1.2.15 第 2 步).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pre_restore_backup_id: Option<String>,
    pub restore_target: String,
    pub restore_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restored_schema_version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operator_id: Option<String>,
}

/// Insert payload for a new `restore_records` row (status starts `running`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct NewRestoreRecord {
    pub id: String,
    pub backup_record_id: String,
    pub pre_restore_backup_id: Option<String>,
    pub restore_target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operator_id: Option<String>,
}

/// Input payload for `backup_create` (docs/17 §5.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct BackupCreateInput {
    /// Optional backup scope; defaults to `database_and_assets`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// Optional human-readable reason; recorded in the backup manifest as a
    /// non-secret note (never a credential value).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Retention period in days; omitted means keep until manually removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retention_days: Option<u32>,
}

/// Result payload for `backup_create`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct BackupCreateResult {
    pub backup_record_id: String,
    /// Long-running operation correlation id (docs/17 §7); equals the backup record id.
    pub job_id: String,
    pub status: String,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Number)]
    pub backup_size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest_reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_at: Option<String>,
    pub asset_count: u32,
    pub database_included: bool,
}

/// One object that a restore would replace or reinstate (preview payload).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct RestoreObject {
    /// `database` or `asset`.
    pub kind: String,
    /// Logical snapshot / relative asset name; no absolute path.
    pub relative_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Number)]
    pub size_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
}

/// Preview payload for `restore_preview`: objects to be replaced plus risk notes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct RestorePreviewResult {
    pub backup: BackupRecordEntry,
    pub objects: Vec<RestoreObject>,
    pub risks: Vec<String>,
    pub manifest_present: bool,
}

/// Result payload for `restore_execute`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct RestoreExecuteResult {
    pub restore_record_id: String,
    pub backup_record_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pre_restore_backup_id: Option<String>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restored_schema_version: Option<u32>,
    /// True when the in-process database pool was invalidated after a database
    /// restore: the application must be restarted before further writes; the
    /// backend rejects backup/restore operations until then (docs/04 V1.2.15
    /// 第 10 步「恢复后台 worker 和业务访问」).
    pub restart_required: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_vocabulary_is_validated() {
        assert!(valid_backup_scope(SCOPE_DATABASE_AND_ASSETS));
        assert!(valid_backup_scope(SCOPE_DATABASE_ONLY));
        assert!(valid_backup_scope(SCOPE_ASSETS_ONLY));
        assert!(!valid_backup_scope("remote_nas"));
        assert!(!valid_backup_scope(""));
    }

    #[test]
    fn backup_record_optional_fields_are_omitted_when_absent() {
        let entry = BackupRecordEntry {
            id: "b-1".to_string(),
            backup_type: BACKUP_TYPE_MANUAL.to_string(),
            backup_location: "local".to_string(),
            backup_size: None,
            checksum: None,
            backup_status: STATUS_PENDING.to_string(),
            created_at: "2027-01-01T00:00:00Z".to_string(),
            completed_at: None,
            backup_scope: Some(SCOPE_DATABASE_AND_ASSETS.to_string()),
            source_database_engine: None,
            database_schema_version: None,
            app_version: None,
            manifest_reference: None,
            encryption_status: None,
            verified_at: None,
            retention_until: None,
            error_message: None,
        };
        let value = serde_json::to_value(&entry).expect("serialize");
        assert!(value.get("backup_size").is_none());
        assert!(value.get("checksum").is_none());
        assert!(value.get("completed_at").is_none());
        assert!(value.get("error_message").is_none());
        assert_eq!(
            value["backup_scope"],
            serde_json::Value::from(SCOPE_DATABASE_AND_ASSETS)
        );
    }
}
