//! Backup / restore application service (docs/04 §11、V1.2.15; docs/15 §9; docs/17 §5.5).
//!
//! Orchestration goes through the domain ports: the service owns input validation,
//! record lifecycle, audit entry assembly and failure rollback bookkeeping. Physical
//! snapshot / verification / restore mechanics belong to the infra adapter. File IO and
//! hashing never run inside a database transaction (docs/06 §5.4).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use domain::port::{BackupOperationsPort, BackupRepository, PhysicalBackup, VerificationReport};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::backup::{
    valid_backup_scope, BackupCreateInput, BackupCreateResult, BackupRecordEntry, NewBackupRecord,
    NewRestoreRecord, RestoreExecuteResult, RestoreObject, RestorePreviewResult,
    BACKUP_TYPE_MANUAL, BACKUP_TYPE_PRE_RESTORE, ENCRYPTION_NONE, SCOPE_ASSETS_ONLY,
    SCOPE_DATABASE_AND_ASSETS, SCOPE_DATABASE_ONLY, STATUS_COMPLETED, STATUS_FAILED,
    STATUS_VERIFIED, VERIFICATION_OK,
};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageRequest, PageResult};
use shared::time;
use shared::trace::TraceId;

/// Maximum retention period in days (conservative ceiling; docs/04 §11.2).
const MAX_RETENTION_DAYS: u32 = 3650;

/// Maximum length of the free-form backup reason recorded in the manifest.
const MAX_REASON_LEN: usize = 500;

/// Application service for backup and restore use cases.
pub struct BackupRestoreService<R, O> {
    backups: R,
    ops: O,
    /// Set after a database restore invalidated the in-process pool; write paths
    /// are rejected until the process restarts (docs/04 V1.2.15 第 10 步).
    restart_required: Arc<AtomicBool>,
}

impl<R, O> BackupRestoreService<R, O>
where
    R: BackupRepository,
    O: BackupOperationsPort,
{
    pub fn new(backups: R, ops: O) -> Self {
        Self {
            backups,
            ops,
            restart_required: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Rejects backup/restore writes once a restore required a restart.
    fn reject_if_restart_required(&self) -> Result<(), AppError> {
        if self.restart_required.load(Ordering::SeqCst) {
            return Err(AppError::new(
                ErrorCode::PRECONDITION_FAILED,
                "数据库已恢复，应用需重启后再执行备份或恢复操作",
                Some(serde_json::json!({ "restart_required": true })),
                TraceId::generate(),
            ));
        }
        Ok(())
    }

    /// Creates a manual backup: record → physical snapshot → integrity verify → record
    /// verified → audit. Any failure marks the record `failed` and writes a failure audit.
    pub async fn backup_create(
        &self,
        input: BackupCreateInput,
        trace_id: &TraceId,
    ) -> Result<BackupCreateResult, AppError> {
        self.reject_if_restart_required()?;
        let scope = input
            .scope
            .unwrap_or_else(|| SCOPE_DATABASE_AND_ASSETS.to_string());
        validate_scope(&scope, trace_id)?;
        if let Some(reason) = input.reason.as_deref() {
            if reason.trim().len() > MAX_REASON_LEN {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "reason 超出允许长度",
                    Some(
                        serde_json::json!({ "field": "reason", "max": MAX_REASON_LEN }),
                    ),
                    trace_id.clone(),
                ));
            }
        }
        if let Some(days) = input.retention_days {
            if days > MAX_RETENTION_DAYS {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "retention_days 超出允许上限",
                    Some(
                        serde_json::json!({ "field": "retention_days", "max": MAX_RETENTION_DAYS }),
                    ),
                    trace_id.clone(),
                ));
            }
        }
        let retention_until = input.retention_days.map(time::timestamp_after_days);

        let (record, physical) = self
            .run_backup(
                BACKUP_TYPE_MANUAL,
                &scope,
                retention_until.as_deref(),
                input.reason.as_deref(),
                trace_id,
            )
            .await?;

        let asset_count = physical.manifest.assets.len() as u32;
        let database_included = physical.manifest.database.is_some();
        Ok(BackupCreateResult {
            backup_record_id: record.id.clone(),
            job_id: record.id.clone(),
            status: record.backup_status,
            scope,
            backup_size: record.backup_size,
            checksum: record.checksum,
            manifest_reference: record.manifest_reference,
            verified_at: record.verified_at,
            asset_count,
            database_included,
        })
    }

    /// Paged backup history, newest first.
    pub async fn backup_list(
        &self,
        page: PageRequest,
        trace_id: &TraceId,
    ) -> Result<PageResult<BackupRecordEntry>, AppError> {
        let validated = page.validated(trace_id)?;
        self.backups.list_backups(&validated).await
    }

    /// Pre-restore preview: lists objects that would be replaced and the risk notes.
    /// Read-only; never mutates live data (docs/17 §5.5 `restore_preview`).
    pub async fn restore_preview(
        &self,
        backup_id: &str,
        trace_id: &TraceId,
    ) -> Result<RestorePreviewResult, AppError> {
        if backup_id.trim().is_empty() {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "backup id 不能为空",
                Some(serde_json::json!({ "field": "backup_id" })),
                trace_id.clone(),
            ));
        }
        let record = self.backups.get_backup(backup_id).await?;
        if record.backup_status == STATUS_FAILED {
            return Err(AppError::new(
                ErrorCode::PRECONDITION_FAILED,
                "失败的备份不能用于恢复",
                Some(serde_json::json!({ "backup_id": backup_id })),
                trace_id.clone(),
            ));
        }

        let verification = self
            .ops
            .verify_backup(&record)
            .await
            .unwrap_or(VerificationReport {
                ok: false,
                integrity_check: String::new(),
                checked_assets: 0,
                missing_assets: Vec::new(),
                hash_mismatches: Vec::new(),
            });

        let manifest = match self.ops.read_manifest(&record).await {
            Ok(manifest) => manifest,
            Err(_) => {
                return Ok(RestorePreviewResult {
                    backup: record,
                    objects: Vec::new(),
                    risks: vec!["manifest 缺失或无法解析".to_string()],
                    manifest_present: false,
                });
            }
        };

        let mut objects = Vec::new();
        if let Some(database) = &manifest.database {
            objects.push(RestoreObject {
                kind: "database".to_string(),
                relative_name: database.file_name.clone(),
                size_bytes: Some(database.size_bytes),
                checksum: Some(database.checksum_sha256.clone()),
            });
        }
        for asset in &manifest.assets {
            objects.push(RestoreObject {
                kind: "asset".to_string(),
                relative_name: asset.relative_path.clone(),
                size_bytes: Some(asset.size_bytes),
                checksum: Some(asset.checksum_sha256.clone()),
            });
        }

        let mut risks = Vec::new();
        if record.backup_status != STATUS_VERIFIED {
            risks.push("备份尚未通过完整性校验，恢复前请先完成校验".to_string());
        }
        if !verification.ok {
            risks.push("备份完整性校验未通过".to_string());
        }
        if !verification.missing_assets.is_empty() {
            risks.push(format!(
                "缺少 {} 个资产文件",
                verification.missing_assets.len()
            ));
        }
        if !verification.hash_mismatches.is_empty() {
            risks.push("部分资产哈希与 manifest 不一致".to_string());
        }

        Ok(RestorePreviewResult {
            backup: record,
            objects,
            risks,
            manifest_present: true,
        })
    }

    /// Executes a restore: verify target → create pre-restore backup of current state →
    /// staged physical restore → record completed. On any failure the restore record is
    /// marked `failed`; the pre-restore backup keeps the original data recoverable.
    pub async fn restore_execute(
        &self,
        backup_id: &str,
        trace_id: &TraceId,
    ) -> Result<RestoreExecuteResult, AppError> {
        self.reject_if_restart_required()?;
        if backup_id.trim().is_empty() {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "backup id 不能为空",
                Some(serde_json::json!({ "field": "backup_id" })),
                trace_id.clone(),
            ));
        }
        let record = self.backups.get_backup(backup_id).await?;
        if record.backup_status == STATUS_FAILED {
            return Err(AppError::new(
                ErrorCode::PRECONDITION_FAILED,
                "失败的备份不能用于恢复",
                Some(serde_json::json!({ "backup_id": backup_id })),
                trace_id.clone(),
            ));
        }

        let verification = self.ops.verify_backup(&record).await?;
        if !verification.ok {
            let code = if !verification.hash_mismatches.is_empty() {
                ErrorCode::HASH_MISMATCH
            } else {
                ErrorCode::DB_CORRUPT
            };
            return Err(AppError::new(
                code,
                "备份完整性校验未通过，已中止恢复，原数据未改动",
                None,
                trace_id.clone(),
            ));
        }

        // Step 1 (docs/04 §11.5、V1.2.15 第 2 步): back up the current state first.
        let pre_scope = record
            .backup_scope
            .clone()
            .unwrap_or_else(|| SCOPE_DATABASE_AND_ASSETS.to_string());
        let (pre_record, _) = match self
            .run_backup(
                BACKUP_TYPE_PRE_RESTORE,
                &pre_scope,
                None,
                Some("restore pre-checkpoint"),
                trace_id,
            )
            .await
        {
            Ok(ok) => ok,
            Err(err) => {
                return Err(AppError::new(
                    ErrorCode::BACKUP_FAILED,
                    "前置备份创建失败，已中止恢复，原数据未改动",
                    Some(serde_json::json!({ "backup_id": backup_id, "cause": err.code })),
                    trace_id.clone(),
                ));
            }
        };

        let restore_id = new_uuid();
        let new_restore = NewRestoreRecord {
            id: restore_id.clone(),
            backup_record_id: backup_id.to_string(),
            pre_restore_backup_id: Some(pre_record.id.clone()),
            restore_target: pre_scope,
            operator_id: None,
        };
        self.backups.insert_restore(&new_restore).await?;

        let physical = match self.ops.restore_backup(&record).await {
            Ok(physical) => physical,
            Err(err) => {
                let _ = self
                    .backups
                    .mark_restore_failed(&restore_id, err.message.as_str())
                    .await;
                self.audit_failure("restore.execute", backup_id, &err, trace_id)
                    .await;
                return Err(AppError::new(
                    ErrorCode::RESTORE_FAILED,
                    "恢复失败，原数据可由前置备份回滚",
                    None,
                    trace_id.clone(),
                ));
            }
        };

        // 物理恢复已完成。单库场景下快照会回滚快照时点之后写入的备份/恢复元数据；
        // 此处完成状态与审计为尽力而为回写，不把已成功的物理恢复降级为失败。
        // 数据库恢复后进程内池已被适配器关闭：置重启标记，拒绝后续备份/恢复写入，
        // 待进程重启后由启动流程重建连接池（docs/04 V1.2.15 第 10 步）。
        if physical.restart_required {
            self.restart_required.store(true, Ordering::SeqCst);
        }
        let _ = self
            .backups
            .mark_restore_completed(
                &restore_id,
                VERIFICATION_OK,
                physical.restored_schema_version,
            )
            .await;

        let after = serde_json::json!({
            "restore_record_id": restore_id,
            "pre_restore_backup_id": pre_record.id,
            "status": STATUS_COMPLETED,
            "restart_required": physical.restart_required,
        });
        self.audit_success("restore.execute", backup_id, after, trace_id)
            .await;

        Ok(RestoreExecuteResult {
            restore_record_id: restore_id,
            backup_record_id: backup_id.to_string(),
            pre_restore_backup_id: Some(pre_record.id),
            status: STATUS_COMPLETED.to_string(),
            verification_status: Some(VERIFICATION_OK.to_string()),
            restored_schema_version: Some(physical.restored_schema_version),
            restart_required: physical.restart_required,
        })
    }

    /// Shared backup pipeline: insert pending record → physical snapshot → verify →
    /// mark verified → audit. Used for both manual backups and pre-restore checkpoints.
    async fn run_backup(
        &self,
        backup_type: &str,
        scope: &str,
        retention_until: Option<&str>,
        reason: Option<&str>,
        trace_id: &TraceId,
    ) -> Result<(BackupRecordEntry, PhysicalBackup), AppError> {
        let backup_id = new_uuid();
        let new_record = NewBackupRecord {
            id: backup_id.clone(),
            backup_type: backup_type.to_string(),
            backup_location: "local".to_string(),
            backup_scope: scope.to_string(),
            source_database_engine: "sqlite".to_string(),
            database_schema_version: 0,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            encryption_status: ENCRYPTION_NONE.to_string(),
            retention_until: retention_until.map(str::to_string),
        };
        let record = self.backups.insert_backup(&new_record).await?;

        let physical = match self
            .ops
            .create_backup(&backup_id, backup_type, scope, retention_until, reason)
            .await
        {
            Ok(physical) => physical,
            Err(err) => {
                let _ = self
                    .backups
                    .mark_backup_failed(&backup_id, err.code.as_str(), err.message.as_str())
                    .await;
                self.audit_failure("backup.create", &backup_id, &err, trace_id)
                    .await;
                return Err(err);
            }
        };

        let verification = match self.ops.verify_backup(&record).await {
            Ok(verification) => verification,
            Err(err) => {
                let _ = self
                    .backups
                    .mark_backup_failed(&backup_id, err.code.as_str(), err.message.as_str())
                    .await;
                self.audit_failure("backup.create", &backup_id, &err, trace_id)
                    .await;
                return Err(err);
            }
        };
        if !verification.ok {
            let code = if !verification.hash_mismatches.is_empty()
                || !verification.missing_assets.is_empty()
            {
                ErrorCode::HASH_MISMATCH
            } else {
                ErrorCode::DB_CORRUPT
            };
            let message = "备份完整性校验未通过";
            let _ = self
                .backups
                .mark_backup_failed(&backup_id, code.code, message)
                .await;
            let failed = AppError::new(code, message, None, trace_id.clone());
            self.audit_failure("backup.create", &backup_id, &failed, trace_id)
                .await;
            return Err(failed);
        }

        self.backups
            .mark_backup_verified(
                &backup_id,
                physical.manifest_checksum.as_str(),
                physical.total_size,
                "manifest.json",
                &time::current_timestamp_iso(),
                physical.manifest.database_schema_version,
            )
            .await?;

        let record = self.backups.get_backup(&backup_id).await?;
        let mut after = serde_json::json!({
            "backup_id": backup_id,
            "scope": scope,
            "status": STATUS_VERIFIED,
            "asset_count": physical.manifest.assets.len(),
        });
        if let Some(reason) = reason {
            after["reason"] = serde_json::Value::from(reason);
        }
        self.audit_success("backup.create", &backup_id, after, trace_id)
            .await;

        Ok((record, physical))
    }

    async fn audit_success(
        &self,
        action: &str,
        resource_id: &str,
        after: serde_json::Value,
        trace_id: &TraceId,
    ) {
        let entry = AuditEntry::new(
            ActorType::User,
            action,
            "backup_record",
            OperationStatus::Success,
            None,
            Some(after),
        )
        .with_resource_id(resource_id)
        .with_trace_id(trace_id.as_str());
        let _ = self.backups.record_audit(&entry).await;
    }

    async fn audit_failure(
        &self,
        action: &str,
        resource_id: &str,
        err: &AppError,
        trace_id: &TraceId,
    ) {
        let after = serde_json::json!({ "result_code": err.code });
        let entry = AuditEntry::new(
            ActorType::User,
            action,
            "backup_record",
            OperationStatus::Failure,
            None,
            Some(after),
        )
        .with_resource_id(resource_id)
        .with_trace_id(trace_id.as_str());
        let _ = self.backups.record_audit(&entry).await;
    }
}

fn validate_scope(scope: &str, trace_id: &TraceId) -> Result<(), AppError> {
    if !valid_backup_scope(scope) {
        return Err(AppError::new(
            ErrorCode::VALIDATION_FAILED,
            "备份范围不合法",
            Some(
                serde_json::json!({ "field": "scope", "allowed": [SCOPE_DATABASE_AND_ASSETS, SCOPE_DATABASE_ONLY, SCOPE_ASSETS_ONLY] }),
            ),
            trace_id.clone(),
        ));
    }
    Ok(())
}
