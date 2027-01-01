//! 账号域审计记录的 SQLite 适配器（实现 `domain::account::AccountAuditPort`）。
//!
//! 审计表只追加（docs/04 V1.2.8、docs/16 §9.1）；快照在 shared `AuditEntry` 构造时
//! 已完成脱敏，本模块只做 JSON 序列化与落库。

use sqlx::SqlitePool;

use domain::account::AccountAuditPort;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;

use crate::account::map_sqlx;

/// SQLite 审计写入适配器。
pub struct SqliteAuditRepository {
    pool: SqlitePool,
}

impl SqliteAuditRepository {
    /// 以连接池构造适配器。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl AccountAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        let before = serialize_snapshot(entry.before_snapshot)?;
        let after = serialize_snapshot(entry.after_snapshot)?;

        sqlx::query(
            "INSERT INTO audit_logs
                (id, actor_type, actor_id, action_type, resource_type, resource_id,
                 before_snapshot_json, after_snapshot_json, operation_status, correlation_id,
                 request_id, actor_source, reason, result_code, trace_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, CURRENT_TIMESTAMP)",
        )
        .bind(new_uuid())
        .bind(actor_type_str(entry.actor_type))
        .bind(entry.actor_id)
        .bind(entry.action_type)
        .bind(entry.resource_type)
        .bind(entry.resource_id)
        .bind(before)
        .bind(after)
        .bind(operation_status_str(entry.operation_status))
        .bind(entry.correlation_id)
        .bind(entry.request_id)
        .bind(entry.actor_source)
        .bind(entry.reason)
        .bind(entry.result_code)
        .bind(entry.trace_id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }
}

fn serialize_snapshot(snapshot: Option<serde_json::Value>) -> Result<Option<String>, AppError> {
    match snapshot {
        Some(value) => serde_json::to_string(&value)
            .map(Some)
            .map_err(|_| AppError::from_code(ErrorCode::INTERNAL_ERROR, TraceId::generate())),
        None => Ok(None),
    }
}

fn actor_type_str(value: ActorType) -> &'static str {
    match value {
        ActorType::User => "user",
        ActorType::System => "system",
        ActorType::Ai => "ai",
    }
}

fn operation_status_str(value: OperationStatus) -> &'static str {
    match value {
        OperationStatus::Success => "success",
        OperationStatus::Failure => "failure",
        OperationStatus::Denied => "denied",
    }
}
