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

// ---------------------------------------------------------------------------
// CredentialStore 端口（W1-06 整改 03：契约分层，按 M0-N-08 与 docs/08 §6.1
// 由 infra-security 下沉至 domain；infra-security 仅作为适配器实现）。
// ---------------------------------------------------------------------------

use std::fmt;

/// Credential adapter error（端口错误类型；Debug/Display 手工实现，
/// 保证不出现凭据明文，也不携带完整 secure_storage_ref，docs/16 §4.1）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialError {
    /// 凭据后端不可用（如 OS keyring 缺失/未链接）；reason 为静态描述，不含密钥。
    Unavailable {
        /// Static, secret-free explanation of why the backend is unavailable.
        reason: String,
    },
    /// 引用的凭据条目不存在。
    NotFound,
    /// 凭据引用不合法（空值或包含控制字符）。
    InvalidReference,
    /// 后端内部故障的归一化错误码（如锁中毒、平台错误类别），不含明文。
    Backend {
        /// Normalized backend error category; never a secret or raw OS message.
        code: String,
    },
}

impl CredentialError {
    /// 归一化错误码（供日志/审计记录；适配器内部码，不进入冻结 AppError 全集）。
    pub fn code(&self) -> &'static str {
        match self {
            CredentialError::Unavailable { .. } => "CREDENTIAL_STORE_UNAVAILABLE",
            CredentialError::NotFound => "CREDENTIAL_NOT_FOUND",
            CredentialError::InvalidReference => "CREDENTIAL_REFERENCE_INVALID",
            CredentialError::Backend { .. } => "CREDENTIAL_BACKEND_ERROR",
        }
    }
}

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CredentialError::Unavailable { reason } => {
                write!(f, "credential store unavailable ({reason})")
            }
            CredentialError::NotFound => write!(f, "credential entry not found"),
            CredentialError::InvalidReference => write!(f, "credential reference invalid"),
            CredentialError::Backend { code } => write!(f, "credential backend error ({code})"),
        }
    }
}

/// 凭据条目状态（status 查询结果；不存在是正常状态而非错误）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialStatus {
    /// 已配置；updated_at 为最近一次写入时间（UTC ISO-8601，可为空）。
    Configured {
        /// Latest write timestamp (UTC ISO-8601) when the backend records it.
        updated_at: Option<String>,
    },
    /// 未配置。
    NotConfigured,
}

/// 密钥载体：Debug/Display 永不暴露明文；明文只能经 expose() 显式取出
/// （docs/16 §4.2：只有 Provider Adapter 发起请求前持有）。
#[derive(Clone, PartialEq, Eq)]
pub struct SecretValue {
    bytes: Vec<u8>,
}

impl SecretValue {
    /// 从字符串构造。
    pub fn from_string(secret: impl Into<String>) -> Self {
        Self {
            bytes: secret.into().into_bytes(),
        }
    }

    /// 从字节构造（密钥本质是字节序列）。
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// 显式取出明文；调用方负责不落日志/数据库/事件（docs/16 §4.2）。
    pub fn expose(&self) -> &[u8] {
        &self.bytes
    }

    /// 是否为空密钥。
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(REDACTED)")
    }
}

impl fmt::Display for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(REDACTED)")
    }
}

/// 凭据引用：指向安全存储中的条目（对应 ai_credentials_refs.secure_storage_ref）。
/// 完整值不写入日志与界面（docs/16 §4.1）；Debug/Display 输出掩码形式。
#[derive(Clone, PartialEq, Eq)]
pub struct CredentialReference {
    value: String,
}

impl CredentialReference {
    /// 校验并构造引用（非空且不含控制字符）。
    pub fn new(value: impl Into<String>) -> Result<Self, CredentialError> {
        let value = value.into();
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err(CredentialError::InvalidReference);
        }
        Ok(Self { value })
    }

    /// 完整引用值；仅限适配器内部与需要真实寻址的调用方使用。
    pub fn as_str(&self) -> &str {
        &self.value
    }

    /// 掩码形式：保留前 4 个字符，其余以 *** 代替。
    pub fn masked(&self) -> String {
        let prefix: String = self.value.chars().take(4).collect();
        format!("{prefix}***")
    }
}

impl fmt::Debug for CredentialReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.masked())
    }
}

impl fmt::Display for CredentialReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.masked())
    }
}

/// Credential storage 端口：set / get / delete / status（W1-06 验收口径）。
///
/// 实现约定：
/// - keyring 后端不可用时必须返回 Unavailable 明确错误，不静默降级、不伪造成功；
/// - get/delete 对不存在的条目返回 NotFound；
/// - 任何实现不得把明文或完整引用写入错误、日志、数据库或事件；
/// - 生产实现禁止 panic/expect：内部故障（如锁中毒）映射为 Backend 明确错误。
pub trait CredentialStore: Send + Sync {
    /// 写入（或覆盖）一个凭据条目。
    fn set(
        &self,
        reference: &CredentialReference,
        secret: SecretValue,
    ) -> Result<(), CredentialError>;

    /// 读取凭据明文；仅 Provider Adapter 发起请求前调用（docs/16 §4.2）。
    fn get(&self, reference: &CredentialReference) -> Result<SecretValue, CredentialError>;

    /// 删除凭据条目（docs/16 §4.3：删除前由上层确认无引用与进行中任务）。
    fn delete(&self, reference: &CredentialReference) -> Result<(), CredentialError>;

    /// 查询条目状态（已配置/未配置）；后端不可用返回明确错误。
    fn status(&self, reference: &CredentialReference) -> Result<CredentialStatus, CredentialError>;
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

/// 下沉到 domain 的凭据端口契约测试（W1-06 整改 03 后口径）。
#[cfg(test)]
mod credential_port_tests {
    use super::{CredentialError, CredentialReference, SecretValue};

    const SECRET: &str = "sk-test-1234567890abcdef-SECRET";

    fn all_errors() -> Vec<CredentialError> {
        vec![
            CredentialError::Unavailable {
                reason: "os keyring missing".to_owned(),
            },
            CredentialError::NotFound,
            CredentialError::InvalidReference,
            CredentialError::Backend {
                code: "platform_error".to_owned(),
            },
        ]
    }

    #[test]
    fn error_display_and_debug_never_contain_secret() {
        for error in all_errors() {
            let rendered = format!("{error} | {error:?}");
            assert!(!rendered.contains(SECRET), "secret leaked: {rendered}");
        }
    }

    #[test]
    fn error_codes_are_normalized_and_stable() {
        assert_eq!(all_errors()[0].code(), "CREDENTIAL_STORE_UNAVAILABLE");
        assert_eq!(all_errors()[1].code(), "CREDENTIAL_NOT_FOUND");
        assert_eq!(all_errors()[2].code(), "CREDENTIAL_REFERENCE_INVALID");
        assert_eq!(all_errors()[3].code(), "CREDENTIAL_BACKEND_ERROR");
    }

    /// 引用掩码：完整值不进日志；Debug/Display 均为掩码形式（docs/16 §4.1）。
    #[test]
    fn reference_display_is_masked() {
        let reference =
            CredentialReference::new("creator-os/ai/openai/main-key").expect("valid reference");
        let rendered = format!("{reference} | {reference:?}");
        assert!(!rendered.contains("creator-os/ai/openai/main-key"));
        assert!(rendered.contains("***"));
    }

    /// SecretValue 的 Debug/Display 永不暴露明文（docs/16 §4.1/§4.2）。
    #[test]
    fn secret_value_debug_and_display_are_redacted() {
        let secret = SecretValue::from_string(SECRET);
        let rendered = format!("{secret:?} | {secret} | {:?}", vec![&secret]);
        assert!(!rendered.contains(SECRET), "secret leaked: {rendered}");
        assert!(rendered.contains("REDACTED"));
    }

    /// 无效引用在端口层即被拒绝（空值/控制字符）。
    #[test]
    fn invalid_reference_is_rejected() {
        assert!(matches!(
            CredentialReference::new(""),
            Err(CredentialError::InvalidReference)
        ));
        assert!(matches!(
            CredentialReference::new("bad\nref"),
            Err(CredentialError::InvalidReference)
        ));
    }

    /// 日志脱敏检索断言（docs/16 §4.2、docs/06 §13.2）：含明文密钥的日志行
    /// 经 shared 脱敏过滤器后必须被掩码。
    #[test]
    fn log_line_with_secret_is_masked_by_shared_redactor() {
        let reference = CredentialReference::new("creator-os/ai/openai/main-key").unwrap();
        let error = CredentialError::NotFound;
        let raw_log_line = format!(
            "credential op failed: {error} ref={} secret={SECRET}",
            reference.as_str()
        );
        let redacted = shared::redact::redact_str(&raw_log_line);
        assert!(!redacted.contains(SECRET), "redaction missed: {redacted}");

        // 本端口的日志口径：只输出归一化错误与掩码引用。
        let normalized = format!("credential op failed: {error} ref={}", reference.masked());
        assert!(!normalized.contains(SECRET));
        assert!(!normalized.contains(reference.as_str()));
    }
}
