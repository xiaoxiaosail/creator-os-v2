//! 执行前审批仓储的 SQLite 适配器。

use std::future::Future;

use domain::repository::{
    AiApprovalRecord, AiApprovalRepository, ApprovalListQuery, NewAiApproval,
};
use domain::status::ApprovalStatus;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::{AssertSqlSafe, Pool, Sqlite};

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

    fn list(
        &self,
        query: &ApprovalListQuery,
    ) -> impl Future<Output = Result<Vec<AiApprovalRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let today_date = query.today_date.clone();
        let status = query.status.map(|s| s.as_str().to_owned());
        let operation_type = query.operation_type.clone();
        let task_id = query.task_id.clone();
        let scope = query.scope.clone();
        let limit = i64::from(query.limit);

        async move {
            let mut clauses: Vec<&str> = Vec::new();
            match scope.as_str() {
                "today" => clauses.push("approval_date = ?"),
                "history" => clauses.push("approval_date < ?"),
                _ => clauses.push("1 = 1"),
            }
            if status.is_some() {
                clauses.push("approval_status = ?");
            }
            if operation_type.is_some() {
                clauses.push("operation_type = ?");
            }
            if task_id.is_some() {
                clauses.push("task_id = ?");
            }
            let where_sql = format!("WHERE {}", clauses.join(" AND "));
            let sql = format!(
                "SELECT * FROM ai_approvals {where_sql}
                 ORDER BY approval_date DESC, created_at DESC, id DESC LIMIT ?"
            );

            let mut q = sqlx::query_as::<_, ApprovalRow>(AssertSqlSafe(sql));
            match scope.as_str() {
                "today" | "history" => q = q.bind(today_date),
                _ => {}
            }
            if let Some(status) = status.as_deref() {
                q = q.bind(status);
            }
            if let Some(operation_type) = operation_type.as_deref() {
                q = q.bind(operation_type);
            }
            if let Some(task_id) = task_id.as_deref() {
                q = q.bind(task_id);
            }
            q = q.bind(limit);

            let rows = q
                .fetch_all(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;
            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn mark_approved(
        &self,
        id: &str,
        approver_id: &str,
        comment: Option<&str>,
        reviewed_at: &str,
        approved_at: &str,
    ) -> impl Future<Output = Result<bool, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let approver_id = approver_id.to_owned();
        let comment = comment.map(str::to_owned);
        let reviewed_at = reviewed_at.to_owned();
        let approved_at = approved_at.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_approvals
                   SET approval_status = 'approved',
                       approver_id = ?,
                       approval_comment = ?,
                       reviewed_at = ?,
                       approved_at = ?
                 WHERE id = ? AND approval_status = 'pending'
                "#,
            )
            .bind(approver_id)
            .bind(comment)
            .bind(reviewed_at)
            .bind(approved_at)
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(result.rows_affected() > 0)
        }
    }

    fn mark_rejected(
        &self,
        id: &str,
        comment: &str,
        reviewed_at: &str,
    ) -> impl Future<Output = Result<bool, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let comment = comment.to_owned();
        let reviewed_at = reviewed_at.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_approvals
                   SET approval_status = 'rejected',
                       approval_comment = ?,
                       reviewed_at = ?
                 WHERE id = ? AND approval_status = 'pending'
                "#,
            )
            .bind(comment)
            .bind(reviewed_at)
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(result.rows_affected() > 0)
        }
    }

    fn mark_cancelled(&self, id: &str) -> impl Future<Output = Result<bool, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_approvals
                   SET approval_status = 'cancelled'
                 WHERE id = ? AND approval_status IN ('pending', 'approved')
                "#,
            )
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(result.rows_affected() > 0)
        }
    }

    fn mark_expired(&self, id: &str) -> impl Future<Output = Result<bool, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_approvals
                   SET approval_status = 'expired'
                 WHERE id = ? AND approval_status IN ('pending', 'approved')
                "#,
            )
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(result.rows_affected() > 0)
        }
    }

    fn destroy(
        &self,
        id: &str,
        destroyed_at: &str,
    ) -> impl Future<Output = Result<bool, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let destroyed_at = destroyed_at.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_approvals
                   SET approval_status = 'destroyed',
                       proposed_change_reference = NULL,
                       approval_comment = NULL,
                       destroyed_at = ?
                 WHERE id = ?
                   AND approval_status = 'pending'
                   AND reviewed_at IS NULL
                "#,
            )
            .bind(destroyed_at)
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(result.rows_affected() > 0)
        }
    }

    fn list_due_destruction(
        &self,
        today_date: &str,
    ) -> impl Future<Output = Result<Vec<AiApprovalRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let today_date = today_date.to_owned();
        async move {
            // docs/09 §3.4：12/1 创建，12/9 00:00 销毁；`approval_date + 8 天` 已到本地今日即到期。
            let rows = sqlx::query_as::<_, ApprovalRow>(
                r#"
                SELECT * FROM ai_approvals
                 WHERE approval_status = 'pending'
                   AND reviewed_at IS NULL
                   AND date(approval_date, '+8 days') <= date(?)
                 ORDER BY approval_date ASC, created_at ASC
                "#,
            )
            .bind(today_date)
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;
            rows.into_iter().map(TryInto::try_into).collect()
        }
    }
}
