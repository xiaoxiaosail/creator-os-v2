//! SQLite adapter for audit records (`audit_logs`, docs/04 §5.14, docs/16 §9.1).

use std::sync::Arc;

use sqlx::{Row, SqlitePool};

use domain::port::AuditLogRepository;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};
use shared::redact::redact_json;
use shared::system::AuditLogEntry;

use crate::error::SqliteError;

/// Audit log read repository backed by the SQLite pool.
pub struct SqliteAuditLogRepository {
    pool: Arc<SqlitePool>,
}

impl SqliteAuditLogRepository {
    pub fn new(pool: Arc<SqlitePool>) -> Self {
        Self { pool }
    }
}

impl AuditLogRepository for SqliteAuditLogRepository {
    async fn list(
        &self,
        resource_type: Option<&str>,
        action_type: Option<&str>,
        page: &ValidatedPage,
    ) -> Result<PageResult<AuditLogEntry>, AppError> {
        let (count_sql, select_sql) = match (resource_type, action_type) {
            (Some(_), Some(_)) => (
                "SELECT COUNT(*) FROM audit_logs WHERE resource_type = ? AND action_type = ?",
                "SELECT id, actor_type, actor_id, action_type, resource_type, resource_id,
                        before_snapshot_json, after_snapshot_json, operation_status, correlation_id,
                        request_id, actor_source, reason, result_code, trace_id, created_at
                 FROM audit_logs
                 WHERE resource_type = ? AND action_type = ?
                 ORDER BY created_at DESC, id DESC
                 LIMIT ? OFFSET ?",
            ),
            (Some(_), None) => (
                "SELECT COUNT(*) FROM audit_logs WHERE resource_type = ?",
                "SELECT id, actor_type, actor_id, action_type, resource_type, resource_id,
                        before_snapshot_json, after_snapshot_json, operation_status, correlation_id,
                        request_id, actor_source, reason, result_code, trace_id, created_at
                 FROM audit_logs
                 WHERE resource_type = ?
                 ORDER BY created_at DESC, id DESC
                 LIMIT ? OFFSET ?",
            ),
            (None, Some(_)) => (
                "SELECT COUNT(*) FROM audit_logs WHERE action_type = ?",
                "SELECT id, actor_type, actor_id, action_type, resource_type, resource_id,
                        before_snapshot_json, after_snapshot_json, operation_status, correlation_id,
                        request_id, actor_source, reason, result_code, trace_id, created_at
                 FROM audit_logs
                 WHERE action_type = ?
                 ORDER BY created_at DESC, id DESC
                 LIMIT ? OFFSET ?",
            ),
            (None, None) => (
                "SELECT COUNT(*) FROM audit_logs",
                "SELECT id, actor_type, actor_id, action_type, resource_type, resource_id,
                        before_snapshot_json, after_snapshot_json, operation_status, correlation_id,
                        request_id, actor_source, reason, result_code, trace_id, created_at
                 FROM audit_logs
                 ORDER BY created_at DESC, id DESC
                 LIMIT ? OFFSET ?",
            ),
        };

        let mut count_query = sqlx::query_scalar::<_, i64>(count_sql);
        if let Some(resource_type) = resource_type {
            count_query = count_query.bind(resource_type);
        }
        if let Some(action_type) = action_type {
            count_query = count_query.bind(action_type);
        }
        let total: i64 = count_query
            .fetch_one(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let offset = ((page.page - 1) * page.page_size) as i64;
        let mut select_query = sqlx::query(select_sql);
        if let Some(resource_type) = resource_type {
            select_query = select_query.bind(resource_type);
        }
        if let Some(action_type) = action_type {
            select_query = select_query.bind(action_type);
        }
        let rows = select_query
            .bind(page.page_size)
            .bind(offset)
            .fetch_all(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let before: Option<String> = row
                .try_get("before_snapshot_json")
                .map_err(SqliteError::Access)?;
            let after: Option<String> = row
                .try_get("after_snapshot_json")
                .map_err(SqliteError::Access)?;
            items.push(AuditLogEntry {
                id: row.try_get("id").map_err(SqliteError::Access)?,
                actor_type: row.try_get("actor_type").map_err(SqliteError::Access)?,
                actor_id: row.try_get("actor_id").map_err(SqliteError::Access)?,
                action_type: row.try_get("action_type").map_err(SqliteError::Access)?,
                resource_type: row.try_get("resource_type").map_err(SqliteError::Access)?,
                resource_id: row.try_get("resource_id").map_err(SqliteError::Access)?,
                before_snapshot: before
                    .as_deref()
                    .and_then(|raw| serde_json::from_str(raw).ok())
                    .map(|v| redact_json(&v)),
                after_snapshot: after
                    .as_deref()
                    .and_then(|raw| serde_json::from_str(raw).ok())
                    .map(|v| redact_json(&v)),
                operation_status: row
                    .try_get("operation_status")
                    .map_err(SqliteError::Access)?,
                correlation_id: row.try_get("correlation_id").map_err(SqliteError::Access)?,
                request_id: row.try_get("request_id").map_err(SqliteError::Access)?,
                actor_source: row.try_get("actor_source").map_err(SqliteError::Access)?,
                reason: row.try_get("reason").map_err(SqliteError::Access)?,
                result_code: row.try_get("result_code").map_err(SqliteError::Access)?,
                trace_id: row.try_get("trace_id").map_err(SqliteError::Access)?,
                created_at: row.try_get("created_at").map_err(SqliteError::Access)?,
            });
        }

        Ok(PageResult {
            items,
            total: total as u32,
            page: page.page,
            page_size: page.page_size,
        })
    }
}
