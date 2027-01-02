//! 账号 / 项目域审计记录的 SQLite 适配器（实现 `AccountAuditPort` / `ProjectAuditPort`）。
//!
//! 审计表只追加（docs/04 V1.2.8、docs/16 §9.1）；快照在 shared `AuditEntry` 构造时
//! 已完成脱敏，本模块只做 JSON 序列化与落库。

use sqlx::SqlitePool;

use domain::account::AccountAuditPort;
use domain::ai_task::AiTaskAuditPort;
use domain::asset::AssetAuditPort;
use domain::experiments::ExperimentAuditPort;
use domain::ops::OpsAuditPort;
use domain::prediction::PredictionAuditPort;
use domain::production::ProductionAuditPort;
use domain::project::ProjectAuditPort;
use domain::provider::ProviderAuditPort;
use domain::repository::ApprovalAuditPort;
use domain::research::ResearchAuditPort;
use domain::scoring::ScoringAuditPort;
use domain::script::ScriptAuditPort;
use domain::storyboard::StoryboardAuditPort;
use domain::topic::TopicAuditPort;
use shared::audit::AuditEntry;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;

use crate::account::map_sqlx;

/// SQLite 审计写入适配器。
#[derive(Clone)]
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
        self.insert(entry).await
    }
}

impl ApprovalAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl ProviderAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl AiTaskAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl AssetAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl ProjectAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl TopicAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl ResearchAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl ScoringAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl PredictionAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl ScriptAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl StoryboardAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl ProductionAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl OpsAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl ExperimentAuditPort for SqliteAuditRepository {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.insert(entry).await
    }
}

impl SqliteAuditRepository {
    async fn insert(&self, entry: AuditEntry) -> Result<(), AppError> {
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
        .bind(entry.actor_type.as_str())
        .bind(entry.actor_id)
        .bind(entry.action_type)
        .bind(entry.resource_type)
        .bind(entry.resource_id)
        .bind(before)
        .bind(after)
        .bind(entry.operation_status.as_str())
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
