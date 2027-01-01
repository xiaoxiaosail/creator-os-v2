//! SQLite adapter for `backup_records` / `restore_records` (docs/04 §11, V1.2.15).
//!
//! Each method owns its short database transaction; snapshot creation, hashing and file
//! copy live in the physical operations adapter, never inside a transaction (docs/06 §5.4).

use std::sync::Arc;

use sqlx::{Row, SqlitePool};

use domain::port::BackupRepository;
use shared::audit::AuditEntry;
use shared::backup::{BackupRecordEntry, NewBackupRecord, NewRestoreRecord, RestoreRecordEntry};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

use crate::error::SqliteError;

/// Backup / restore record repository backed by the SQLite pool.
#[derive(Clone)]
pub struct SqliteBackupRepository {
    pool: Arc<SqlitePool>,
}

impl SqliteBackupRepository {
    pub fn new(pool: Arc<SqlitePool>) -> Self {
        Self { pool }
    }
}

impl BackupRepository for SqliteBackupRepository {
    async fn insert_backup(&self, record: &NewBackupRecord) -> Result<BackupRecordEntry, AppError> {
        sqlx::query(
            "INSERT INTO backup_records
                (id, backup_type, backup_location, backup_size, checksum, backup_status,
                 created_at, backup_scope, source_database_engine, database_schema_version,
                 app_version, manifest_reference, encryption_status, verified_at,
                 retention_until, error_message)
             VALUES (?, ?, ?, NULL, NULL, 'pending', CURRENT_TIMESTAMP, ?, ?, ?, ?, NULL, ?,
                     NULL, ?, NULL)",
        )
        .bind(&record.id)
        .bind(&record.backup_type)
        .bind(&record.backup_location)
        .bind(&record.backup_scope)
        .bind(&record.source_database_engine)
        .bind(record.database_schema_version as i64)
        .bind(&record.app_version)
        .bind(&record.encryption_status)
        .bind(record.retention_until.as_deref())
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        self.get_backup(&record.id).await
    }

    async fn list_backups(
        &self,
        page: &ValidatedPage,
    ) -> Result<PageResult<BackupRecordEntry>, AppError> {
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM backup_records")
            .fetch_one(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let offset = ((page.page - 1) * page.page_size) as i64;
        let rows = sqlx::query(
            "SELECT id, backup_type, backup_location, backup_size, checksum, backup_status,
                    created_at, completed_at, backup_scope, source_database_engine,
                    database_schema_version, app_version, manifest_reference, encryption_status,
                    verified_at, retention_until, error_message
             FROM backup_records
             ORDER BY created_at DESC, id DESC
             LIMIT ? OFFSET ?",
        )
        .bind(page.page_size)
        .bind(offset)
        .fetch_all(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        let items = rows
            .iter()
            .map(map_backup_row)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PageResult {
            items,
            total: total as u32,
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn get_backup(&self, id: &str) -> Result<BackupRecordEntry, AppError> {
        let row = sqlx::query(
            "SELECT id, backup_type, backup_location, backup_size, checksum, backup_status,
                    created_at, completed_at, backup_scope, source_database_engine,
                    database_schema_version, app_version, manifest_reference, encryption_status,
                    verified_at, retention_until, error_message
             FROM backup_records
             WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        match row {
            Some(row) => map_backup_row(&row),
            None => Err(AppError::from_code(
                ErrorCode::NOT_FOUND,
                TraceId::generate(),
            )),
        }
    }

    async fn mark_backup_verified(
        &self,
        id: &str,
        checksum: &str,
        size: u64,
        manifest_reference: &str,
        verified_at: &str,
        schema_version: u32,
    ) -> Result<(), AppError> {
        let affected = sqlx::query(
            "UPDATE backup_records
             SET backup_status = 'verified',
                 backup_size = ?,
                 checksum = ?,
                 manifest_reference = ?,
                 verified_at = ?,
                 completed_at = CURRENT_TIMESTAMP,
                 database_schema_version = ?,
                 error_message = NULL
             WHERE id = ?",
        )
        .bind(size as i64)
        .bind(checksum)
        .bind(manifest_reference)
        .bind(verified_at)
        .bind(schema_version as i64)
        .bind(id)
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?
        .rows_affected();

        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::NOT_FOUND,
                TraceId::generate(),
            ));
        }
        Ok(())
    }

    async fn mark_backup_failed(
        &self,
        id: &str,
        error_code: &str,
        error_message: &str,
    ) -> Result<(), AppError> {
        // error_code is kept out of the persisted message envelope; the message itself
        // is already a safe, non-sensitive Chinese description (docs/16 §3.2).
        let _ = error_code;
        sqlx::query(
            "UPDATE backup_records
             SET backup_status = 'failed',
                 completed_at = CURRENT_TIMESTAMP,
                 error_message = ?
             WHERE id = ?",
        )
        .bind(error_message)
        .bind(id)
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;
        Ok(())
    }

    async fn insert_restore(
        &self,
        record: &NewRestoreRecord,
    ) -> Result<RestoreRecordEntry, AppError> {
        sqlx::query(
            "INSERT INTO restore_records
                (id, backup_record_id, pre_restore_backup_id, restore_target, restore_status,
                 started_at, completed_at, error_message, verification_status,
                 restored_schema_version, operator_id)
             VALUES (?, ?, ?, ?, 'running', CURRENT_TIMESTAMP, NULL, NULL, NULL, NULL, ?)",
        )
        .bind(&record.id)
        .bind(&record.backup_record_id)
        .bind(record.pre_restore_backup_id.as_deref())
        .bind(&record.restore_target)
        .bind(record.operator_id.as_deref())
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        self.get_restore(&record.id).await
    }

    async fn mark_restore_completed(
        &self,
        id: &str,
        verification_status: &str,
        restored_schema_version: u32,
    ) -> Result<(), AppError> {
        let affected = sqlx::query(
            "UPDATE restore_records
             SET restore_status = 'completed',
                 completed_at = CURRENT_TIMESTAMP,
                 verification_status = ?,
                 restored_schema_version = ?
             WHERE id = ?",
        )
        .bind(verification_status)
        .bind(restored_schema_version as i64)
        .bind(id)
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?
        .rows_affected();

        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::NOT_FOUND,
                TraceId::generate(),
            ));
        }
        Ok(())
    }

    async fn mark_restore_failed(&self, id: &str, error_message: &str) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE restore_records
             SET restore_status = 'failed',
                 completed_at = CURRENT_TIMESTAMP,
                 error_message = ?
             WHERE id = ?",
        )
        .bind(error_message)
        .bind(id)
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;
        Ok(())
    }

    async fn list_restores(
        &self,
        page: &ValidatedPage,
    ) -> Result<PageResult<RestoreRecordEntry>, AppError> {
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM restore_records")
            .fetch_one(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let offset = ((page.page - 1) * page.page_size) as i64;
        let rows = sqlx::query(
            "SELECT id, backup_record_id, pre_restore_backup_id, restore_target, restore_status,
                    started_at, completed_at, error_message, verification_status,
                    restored_schema_version, operator_id
             FROM restore_records
             ORDER BY started_at DESC, id DESC
             LIMIT ? OFFSET ?",
        )
        .bind(page.page_size)
        .bind(offset)
        .fetch_all(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        let items = rows
            .iter()
            .map(map_restore_row)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PageResult {
            items,
            total: total as u32,
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn record_audit(&self, entry: &AuditEntry) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO audit_logs
                (id, actor_type, actor_id, action_type, resource_type, resource_id,
                 before_snapshot_json, after_snapshot_json, operation_status, correlation_id,
                 request_id, actor_source, reason, result_code, trace_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(new_uuid())
        .bind(entry.actor_type.as_str())
        .bind(entry.actor_id.clone())
        .bind(entry.action_type.as_str())
        .bind(entry.resource_type.as_str())
        .bind(entry.resource_id.clone())
        .bind(entry.before_snapshot.as_ref().map(|v| v.to_string()))
        .bind(entry.after_snapshot.as_ref().map(|v| v.to_string()))
        .bind(entry.operation_status.as_str())
        .bind(entry.correlation_id.clone())
        .bind(entry.request_id.clone())
        .bind(entry.actor_source.clone())
        .bind(entry.reason.clone())
        .bind(entry.result_code.clone())
        .bind(entry.trace_id.as_deref())
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;
        Ok(())
    }
}

impl SqliteBackupRepository {
    async fn get_restore(&self, id: &str) -> Result<RestoreRecordEntry, AppError> {
        let row = sqlx::query(
            "SELECT id, backup_record_id, pre_restore_backup_id, restore_target, restore_status,
                    started_at, completed_at, error_message, verification_status,
                    restored_schema_version, operator_id
             FROM restore_records
             WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        match row {
            Some(row) => map_restore_row(&row),
            None => Err(AppError::from_code(
                ErrorCode::NOT_FOUND,
                TraceId::generate(),
            )),
        }
    }
}

fn map_backup_row(row: &sqlx::sqlite::SqliteRow) -> Result<BackupRecordEntry, AppError> {
    let size: Option<i64> = row.try_get("backup_size").map_err(SqliteError::Access)?;
    let schema_version: Option<i64> = row
        .try_get("database_schema_version")
        .map_err(SqliteError::Access)?;
    Ok(BackupRecordEntry {
        id: row.try_get("id").map_err(SqliteError::Access)?,
        backup_type: row.try_get("backup_type").map_err(SqliteError::Access)?,
        backup_location: row
            .try_get("backup_location")
            .map_err(SqliteError::Access)?,
        backup_size: size.map(|v| v as u64),
        checksum: row.try_get("checksum").map_err(SqliteError::Access)?,
        backup_status: row.try_get("backup_status").map_err(SqliteError::Access)?,
        created_at: row.try_get("created_at").map_err(SqliteError::Access)?,
        completed_at: row.try_get("completed_at").map_err(SqliteError::Access)?,
        backup_scope: row.try_get("backup_scope").map_err(SqliteError::Access)?,
        source_database_engine: row
            .try_get("source_database_engine")
            .map_err(SqliteError::Access)?,
        database_schema_version: schema_version.map(|v| v as u32),
        app_version: row.try_get("app_version").map_err(SqliteError::Access)?,
        manifest_reference: row
            .try_get("manifest_reference")
            .map_err(SqliteError::Access)?,
        encryption_status: row
            .try_get("encryption_status")
            .map_err(SqliteError::Access)?,
        verified_at: row.try_get("verified_at").map_err(SqliteError::Access)?,
        retention_until: row
            .try_get("retention_until")
            .map_err(SqliteError::Access)?,
        error_message: row.try_get("error_message").map_err(SqliteError::Access)?,
    })
}

fn map_restore_row(row: &sqlx::sqlite::SqliteRow) -> Result<RestoreRecordEntry, AppError> {
    let schema_version: Option<i64> = row
        .try_get("restored_schema_version")
        .map_err(SqliteError::Access)?;
    Ok(RestoreRecordEntry {
        id: row.try_get("id").map_err(SqliteError::Access)?,
        backup_record_id: row
            .try_get("backup_record_id")
            .map_err(SqliteError::Access)?,
        pre_restore_backup_id: row
            .try_get("pre_restore_backup_id")
            .map_err(SqliteError::Access)?,
        restore_target: row.try_get("restore_target").map_err(SqliteError::Access)?,
        restore_status: row.try_get("restore_status").map_err(SqliteError::Access)?,
        started_at: row.try_get("started_at").map_err(SqliteError::Access)?,
        completed_at: row.try_get("completed_at").map_err(SqliteError::Access)?,
        error_message: row.try_get("error_message").map_err(SqliteError::Access)?,
        verification_status: row
            .try_get("verification_status")
            .map_err(SqliteError::Access)?,
        restored_schema_version: schema_version.map(|v| v as u32),
        operator_id: row.try_get("operator_id").map_err(SqliteError::Access)?,
    })
}
