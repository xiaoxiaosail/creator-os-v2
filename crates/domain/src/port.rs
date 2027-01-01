//! Port traits owned by the domain layer (docs/06 §5.1, M0-N-08).
//!
//! The application layer orchestrates through these traits; `infra-*` crates provide the
//! adapters that implement them. Ports must not leak infrastructure types into the
//! domain or application layers.

use shared::audit::AuditEntry;
use shared::backup::{
    BackupManifest, BackupRecordEntry, NewBackupRecord, NewRestoreRecord, RestoreRecordEntry,
};
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};
use shared::system::{
    AuditLogEntry, DatabaseStatus, MigrationEntry, NotificationEntry, SettingEntry,
    SettingUpdateItem, SystemLogEntry,
};

/// System clock port; all timestamps are produced as UTC ISO-8601 strings.
pub trait Clock {
    /// Current time as an RFC 3339 UTC string.
    fn now_iso(&self) -> String;
}

/// Identifier generator port (UUID v4).
pub trait IdGenerator {
    /// Generates a new identifier string.
    fn new_id(&self) -> String;
}

/// Audit write port: persists one append-only audit record.
pub trait AuditPort {
    /// Records an audit entry; implementations redact snapshots before persistence.
    fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}

/// Transaction boundary port (docs/06 §5.4, docs/04 V1.2.13).
///
/// The SQLite adapter implements this over a SQLx transaction; application services
/// drive the boundary through [`in_transaction`]. No AI calls, network requests, file
/// IO, hashing or backups may run inside the transaction.
pub trait UnitOfWork {
    /// Error type returned by transaction operations.
    type Error;

    /// Opens a new transaction.
    fn begin(&mut self) -> Result<(), Self::Error>;
    /// Commits the transaction; called only when the use-case closure returned `Ok`.
    fn commit(&mut self) -> Result<(), Self::Error>;
    /// Rolls the transaction back; called on closure failure or commit failure.
    fn rollback(&mut self) -> Result<(), Self::Error>;
}

/// Runs `f` inside a transaction: begin → `f` → commit on `Ok`, rollback on `Err`.
///
/// If the closure fails, the transaction is rolled back. A commit failure also triggers
/// a best-effort rollback before the error is propagated.
pub fn in_transaction<U, E, F, T>(uow: &mut U, f: F) -> Result<T, E>
where
    U: UnitOfWork<Error = E>,
    F: FnOnce() -> Result<T, E>,
{
    uow.begin()?;
    match f() {
        Ok(value) => {
            if let Err(err) = uow.commit() {
                let _ = uow.rollback();
                return Err(err);
            }
            Ok(value)
        }
        Err(err) => {
            let _ = uow.rollback();
            Err(err)
        }
    }
}

/// System settings repository port (docs/04 §5.14 `system_settings`).
#[allow(async_fn_in_trait)]
pub trait SystemSettingsRepository {
    /// Lists all stored settings; values are redacted on the read path.
    async fn list(&self) -> Result<Vec<SettingEntry>, AppError>;

    /// Upserts a batch of settings and records one audit entry in the same boundary.
    async fn update(&self, items: &[SettingUpdateItem], audit: &AuditEntry)
        -> Result<(), AppError>;
}

/// System log read port (docs/04 §5.14 `system_logs`, docs/16 §9.2).
#[allow(async_fn_in_trait)]
pub trait SystemLogRepository {
    async fn list(
        &self,
        level: Option<&str>,
        page: &ValidatedPage,
    ) -> Result<PageResult<SystemLogEntry>, AppError>;
}

/// Audit log read port (docs/04 §5.14 `audit_logs`, docs/16 §9.1).
#[allow(async_fn_in_trait)]
pub trait AuditLogRepository {
    async fn list(
        &self,
        resource_type: Option<&str>,
        action_type: Option<&str>,
        page: &ValidatedPage,
    ) -> Result<PageResult<AuditLogEntry>, AppError>;
}

/// Notification repository port (docs/04 V1.2 §`notifications`, PRD CORE-004).
#[allow(async_fn_in_trait)]
pub trait NotificationRepository {
    async fn list(
        &self,
        only_unread: bool,
        page: &ValidatedPage,
    ) -> Result<PageResult<NotificationEntry>, AppError>;

    /// Marks one notification read; unknown id maps to `NOT_FOUND`.
    async fn mark_read(&self, id: &str) -> Result<(), AppError>;

    /// Marks every unread notification read; returns the number affected.
    async fn mark_all_read(&self) -> Result<u32, AppError>;

    /// Counts unread notifications.
    async fn unread_count(&self) -> Result<u32, AppError>;
}

/// Migration record read port (docs/04 §5.14 `database_migrations`).
#[allow(async_fn_in_trait)]
pub trait MigrationRepository {
    async fn list(&self, page: &ValidatedPage) -> Result<PageResult<MigrationEntry>, AppError>;

    /// Read-only database status summary; no absolute file path is exposed.
    async fn database_status(&self) -> Result<DatabaseStatus, AppError>;
}

/// Persistence port for `backup_records` / `restore_records` (docs/04 §11, V1.2.15).
///
/// Each method owns its short database transaction; file IO and hashing happen outside
/// the transaction boundary (docs/06 §5.4).
#[allow(async_fn_in_trait)]
pub trait BackupRepository {
    /// Inserts a backup record starting from `pending`.
    async fn insert_backup(&self, record: &NewBackupRecord) -> Result<BackupRecordEntry, AppError>;

    /// Paged backup history, newest first.
    async fn list_backups(
        &self,
        page: &ValidatedPage,
    ) -> Result<PageResult<BackupRecordEntry>, AppError>;

    /// Loads one backup record; `NOT_FOUND` when absent.
    async fn get_backup(&self, id: &str) -> Result<BackupRecordEntry, AppError>;

    /// Marks a backup verified: snapshot/asset checksums, size, manifest reference,
    /// schema version and `verified_at` are persisted in one short boundary.
    async fn mark_backup_verified(
        &self,
        id: &str,
        checksum: &str,
        size: u64,
        manifest_reference: &str,
        verified_at: &str,
        schema_version: u32,
    ) -> Result<(), AppError>;

    /// Marks a backup `failed` and records a safe, non-sensitive error message.
    async fn mark_backup_failed(
        &self,
        id: &str,
        error_code: &str,
        error_message: &str,
    ) -> Result<(), AppError>;

    /// Inserts a restore record starting from `running`.
    async fn insert_restore(
        &self,
        record: &NewRestoreRecord,
    ) -> Result<RestoreRecordEntry, AppError>;

    /// Marks a restore completed with its verification result and restored schema version.
    async fn mark_restore_completed(
        &self,
        id: &str,
        verification_status: &str,
        restored_schema_version: u32,
    ) -> Result<(), AppError>;

    /// Marks a restore `failed` with a safe error message; the pre-restore backup keeps
    /// the original data recoverable.
    async fn mark_restore_failed(&self, id: &str, error_message: &str) -> Result<(), AppError>;

    /// Paged restore history, newest first.
    async fn list_restores(
        &self,
        page: &ValidatedPage,
    ) -> Result<PageResult<RestoreRecordEntry>, AppError>;

    /// Writes one audit entry in its own short boundary (docs/16 §9.1).
    async fn record_audit(&self, entry: &AuditEntry) -> Result<(), AppError>;
}

/// Outcome of a physical snapshot produced outside any database transaction.
#[derive(Debug, Clone)]
pub struct PhysicalBackup {
    pub manifest: BackupManifest,
    /// Logical backup location label; no absolute path.
    pub backup_location: String,
    pub total_size: u64,
    /// SHA-256 (hex) of the serialized manifest file.
    pub manifest_checksum: String,
}

/// Read-only integrity verification report for an existing backup.
#[derive(Debug, Clone)]
pub struct VerificationReport {
    pub ok: bool,
    /// `PRAGMA integrity_check` result of the database snapshot; empty when no snapshot.
    pub integrity_check: String,
    pub checked_assets: u32,
    pub missing_assets: Vec<String>,
    pub hash_mismatches: Vec<String>,
}

/// Outcome of a physical restore that has already passed staged verification.
#[derive(Debug, Clone)]
pub struct PhysicalRestoreReport {
    pub restored_schema_version: u32,
    pub integrity_check: String,
    pub restored_assets: u32,
    /// True when the live database pool was closed after a database restore.
    /// The caller must surface a restart-required signal; further writes through
    /// the stale pool are rejected until the process restarts.
    pub restart_required: bool,
}

/// Physical backup / restore operations port (infra adapter owns the filesystem and
/// snapshot mechanics). The service orchestrates records, audit and failure rollback.
#[allow(async_fn_in_trait)]
pub trait BackupOperationsPort {
    /// Produces a consistent SQLite snapshot (WAL-safe `VACUUM INTO`) plus the asset
    /// inventory under the backup root. `backup_id` names the backup directory.
    async fn create_backup(
        &self,
        backup_id: &str,
        backup_type: &str,
        scope: &str,
        retention_until: Option<&str>,
        reason: Option<&str>,
    ) -> Result<PhysicalBackup, AppError>;

    /// Re-verifies an existing backup: manifest parse, snapshot/asset hashes and
    /// snapshot integrity check. Read-only; never mutates live data.
    async fn verify_backup(
        &self,
        record: &BackupRecordEntry,
    ) -> Result<VerificationReport, AppError>;

    /// Reads and parses the manifest recorded for a backup (read-only).
    async fn read_manifest(&self, record: &BackupRecordEntry) -> Result<BackupManifest, AppError>;

    /// Restores the verified snapshot and assets into the live data paths.
    /// Staged integrity verification runs before any live replacement; on failure the
    /// implementation must leave the original data intact.
    async fn restore_backup(
        &self,
        record: &BackupRecordEntry,
    ) -> Result<PhysicalRestoreReport, AppError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::error::{AppError, ErrorCode};
    use shared::trace::TraceId;

    struct FakeUow {
        began: usize,
        commits: usize,
        rollbacks: usize,
        should_fail_commit: bool,
    }

    impl FakeUow {
        fn new(should_fail_commit: bool) -> Self {
            Self {
                began: 0,
                commits: 0,
                rollbacks: 0,
                should_fail_commit,
            }
        }
    }

    impl UnitOfWork for FakeUow {
        type Error = AppError;

        fn begin(&mut self) -> Result<(), Self::Error> {
            self.began += 1;
            Ok(())
        }

        fn commit(&mut self) -> Result<(), Self::Error> {
            self.commits += 1;
            if self.should_fail_commit {
                Err(AppError::from_code(
                    ErrorCode::INTERNAL_ERROR,
                    TraceId::generate(),
                ))
            } else {
                Ok(())
            }
        }

        fn rollback(&mut self) -> Result<(), Self::Error> {
            self.rollbacks += 1;
            Ok(())
        }
    }

    #[test]
    fn commits_when_closure_succeeds() {
        let mut uow = FakeUow::new(false);
        let result = in_transaction(&mut uow, || Ok::<u32, AppError>(42));
        assert_eq!(result, Ok(42));
        assert_eq!(uow.began, 1);
        assert_eq!(uow.commits, 1);
        assert_eq!(uow.rollbacks, 0);
    }

    #[test]
    fn rolls_back_when_closure_fails() {
        let mut uow = FakeUow::new(false);
        let err = AppError::from_code(ErrorCode::CONFLICT, TraceId::generate());
        let result: Result<(), AppError> = in_transaction(&mut uow, || Err(err));
        assert!(result.is_err());
        assert_eq!(uow.began, 1);
        assert_eq!(uow.commits, 0);
        assert_eq!(uow.rollbacks, 1);
    }

    #[test]
    fn rolls_back_when_commit_fails() {
        let mut uow = FakeUow::new(true);
        let result = in_transaction(&mut uow, || Ok::<u32, AppError>(1));
        assert!(result.is_err());
        assert_eq!(uow.commits, 1);
        assert_eq!(uow.rollbacks, 1);
    }
}
