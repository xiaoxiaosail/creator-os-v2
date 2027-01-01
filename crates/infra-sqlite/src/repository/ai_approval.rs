//! 执行前审批仓储的 SQLite 适配器。

use std::future::Future;

use domain::repository::{AiApprovalRecord, AiApprovalRepository, NewAiApproval};
use domain::status::ApprovalStatus;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct ApprovalRow {
    id: String,
    task_id: String,
    task_run_id: Option<String>,
    operation_type: String,
    target_object_type: String,
    target_object_id: Option<String>,
    proposed_change_reference: Option<String>,
    approval_status: String,
    approver_id: Option<String>,
    approval_comment: Option<String>,
    approval_date: String,
    reviewed_at: Option<String>,
    approved_at: Option<String>,
    destroyed_at: Option<String>,
    created_at: String,
}

impl TryFrom<ApprovalRow> for AiApprovalRecord {
    type Error = AppError;

    fn try_from(row: ApprovalRow) -> Result<Self, Self::Error> {
        let status = ApprovalStatus::from_code(&row.approval_status).ok_or_else(|| {
            AppError::new(
                ErrorCode::INVALID_STATE,
                format!("unknown approval status: {}", row.approval_status),
                None,
                TraceId::generate(),
            )
        })?;
        Ok(Self {
            id: row.id,
            task_id: row.task_id,
            task_run_id: row.task_run_id,
            operation_type: row.operation_type,
            target_object_type: row.target_object_type,
            target_object_id: row.target_object_id,
            proposed_change_reference: row.proposed_change_reference,
            status,
            approver_id: row.approver_id,
            approval_comment: row.approval_comment,
            approval_date: row.approval_date,
            reviewed_at: row.reviewed_at,
            approved_at: row.approved_at,
            destroyed_at: row.destroyed_at,
            created_at: row.created_at,
        })
    }
}

/// [`AiApprovalRepository`] 的 SQLite 实现。
pub struct SqliteAiApprovalRepository {
    pool: Pool<Sqlite>,
}

impl SqliteAiApprovalRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl AiApprovalRepository for SqliteAiApprovalRepository {
    fn create(
        &self,
        new: NewAiApproval,
    ) -> impl Future<Output = Result<AiApprovalRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, ApprovalRow>(
                r#"
                INSERT INTO ai_approvals (
                    id, task_id, task_run_id, operation_type, target_object_type, target_object_id,
                    proposed_change_reference, approval_status, approver_id, approval_comment, approval_date
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.task_id)
            .bind(new.task_run_id)
            .bind(new.operation_type)
            .bind(new.target_object_type)
            .bind(new.target_object_id)
            .bind(new.proposed_change_reference)
            .bind(new.status.as_str())
            .bind(new.approver_id)
            .bind(new.approval_comment)
            .bind(new.approval_date)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<AiApprovalRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, ApprovalRow>(
                r#"
                SELECT * FROM ai_approvals WHERE id = ?
                "#,
            )
            .bind(id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }
}
