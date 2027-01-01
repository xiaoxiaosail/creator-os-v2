//! Shared primitives for Creator OS: the unified `AppError` envelope and frozen error-code
//! catalog, trace IDs, time/ID helpers, pagination DTOs, event envelopes, audit records and
//! log redaction.
//!
//! Layering (docs/06 §5.1, W0-2026-12-31-02 N-05): this crate holds only business-free,
//! IO-free public contracts. It must never depend on `domain`, `application` or any
//! `infra-*` crate, nor on `sqlx`/`tokio`/`tauri`/`reqwest`/`keyring`/`rmcp`.

pub mod audit;
pub mod backup;
pub mod error;
pub mod event;
pub mod id;
pub mod pagination;
pub mod redact;
pub mod system;
pub mod time;
pub mod trace;

pub use audit::{ActorType, AuditEntry, OperationStatus};
pub use backup::{
    AssetBackupEntry, BackupCreateInput, BackupCreateResult, BackupManifest, BackupRecordEntry,
    DbSnapshotEntry, NewBackupRecord, NewRestoreRecord, RestoreExecuteResult, RestoreObject,
    RestorePreviewResult, RestoreRecordEntry,
};
pub use error::{AppError, ErrorCode, ErrorLayer, Retryable};
pub use event::EventEnvelope;
pub use pagination::{PageRequest, PageResult, SortOrder};
pub use redact::redact_str;
pub use system::{
    is_sensitive_setting_key, AuditLogEntry, BootstrapPayload, DatabaseStatus, MigrationEntry,
    NotificationEntry, SettingEntry, SettingUpdateItem, SettingsUpdateInput, SystemLogEntry,
};
pub use time::current_timestamp_iso;
pub use trace::TraceId;

pub use specta;
