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
}
