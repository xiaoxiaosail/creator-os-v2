//! 工作流运行实例仓储的 SQLite 适配器。

use std::future::Future;

use domain::repository::{NewWorkflowRun, WorkflowRunRecord, WorkflowRunRepository};
use domain::status::WorkflowRunStatus;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct RunRow {
    id: String,
    workflow_definition_id: String,
    related_project_id: Option<String>,
    execution_status: String,
    current_step: Option<String>,
    execution_context_json: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    created_at: String,
}

impl TryFrom<RunRow> for WorkflowRunRecord {
    type Error = AppError;

    fn try_from(row: RunRow) -> Result<Self, Self::Error> {
        let status = WorkflowRunStatus::from_code(&row.execution_status).ok_or_else(|| {
            AppError::new(
                ErrorCode::INVALID_STATE,
                format!("unknown workflow run status: {}", row.execution_status),
                None,
                TraceId::generate(),
            )
        })?;
        Ok(Self {
            id: row.id,
            workflow_definition_id: row.workflow_definition_id,
            related_project_id: row.related_project_id,
            status,
            current_step: row.current_step,
            execution_context_json: row.execution_context_json,
            started_at: row.started_at,
            completed_at: row.completed_at,
            created_at: row.created_at,
        })
    }
}

/// [`WorkflowRunRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteWorkflowRunRepository {
    pool: Pool<Sqlite>,
}

impl SqliteWorkflowRunRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl WorkflowRunRepository for SqliteWorkflowRunRepository {
    fn create(
        &self,
        new: NewWorkflowRun,
    ) -> impl Future<Output = Result<WorkflowRunRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, RunRow>(
                r#"
                INSERT INTO workflow_runs (
                    id, workflow_definition_id, related_project_id, execution_status,
                    current_step, execution_context_json
                ) VALUES (?, ?, ?, ?, ?, ?)
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.workflow_definition_id)
            .bind(new.related_project_id)
            .bind(new.status.as_str())
            .bind(new.current_step)
            .bind(new.execution_context_json)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<WorkflowRunRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, RunRow>(
                r#"
                SELECT * FROM workflow_runs WHERE id = ?
                "#,
            )
            .bind(id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn list_runs(
        &self,
        related_project_id: Option<&str>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<WorkflowRunRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let related_project_id = related_project_id.map(|v| v.to_owned());
        async move {
            let rows = sqlx::query_as::<_, RunRow>(
                r#"
                SELECT * FROM workflow_runs
                WHERE (? IS NULL OR related_project_id = ?)
                ORDER BY created_at DESC
                LIMIT ?
                "#,
            )
            .bind(related_project_id.as_deref())
            .bind(related_project_id.as_deref())
            .bind(i64::from(limit))
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn update_status(
        &self,
        id: &str,
        status: WorkflowRunStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE workflow_runs
                SET execution_status = ?,
                    started_at = COALESCE(started_at, CASE WHEN ? = 'running' THEN CURRENT_TIMESTAMP ELSE started_at END),
                    completed_at = CASE WHEN ? IN ('succeeded', 'failed', 'cancelled') THEN CURRENT_TIMESTAMP ELSE completed_at END
                WHERE id = ?
                "#,
            )
            .bind(status.as_str())
            .bind(status.as_str())
            .bind(status.as_str())
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if result.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }

    fn update_current_step(
        &self,
        id: &str,
        current_step: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let current_step = current_step.map(|v| v.to_owned());
        async move {
            let result = sqlx::query("UPDATE workflow_runs SET current_step = ? WHERE id = ?")
                .bind(current_step.as_deref())
                .bind(&id)
                .execute(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if result.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }
}
