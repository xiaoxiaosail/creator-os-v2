//! AI 任务仓储的 SQLite 适配器。

use std::future::Future;

use domain::repository::{AiTaskRecord, AiTaskRepository, NewAiTask};
use domain::status::AiTaskStatus;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct TaskRow {
    id: String,
    task_name: String,
    task_type: String,
    connection_type: String,
    provider_id: Option<String>,
    model_id: Option<String>,
    client_id: Option<String>,
    source_module: String,
    source_object_type: Option<String>,
    source_object_id: Option<String>,
    related_project_id: Option<String>,
    task_status: String,
    priority: i32,
    input_summary: Option<String>,
    input_reference: Option<String>,
    created_by: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    created_at: String,
    updated_at: String,
}

impl TryFrom<TaskRow> for AiTaskRecord {
    type Error = AppError;

    fn try_from(row: TaskRow) -> Result<Self, Self::Error> {
        let status = AiTaskStatus::from_code(&row.task_status).ok_or_else(|| {
            AppError::new(
                ErrorCode::INVALID_STATE,
                format!("unknown ai task status: {}", row.task_status),
                None,
                TraceId::generate(),
            )
        })?;
        Ok(Self {
            id: row.id,
            task_name: row.task_name,
            task_type: row.task_type,
            connection_type: row.connection_type,
            provider_id: row.provider_id,
            model_id: row.model_id,
            client_id: row.client_id,
            source_module: row.source_module,
            source_object_type: row.source_object_type,
            source_object_id: row.source_object_id,
            related_project_id: row.related_project_id,
            status,
            priority: row.priority,
            input_summary: row.input_summary,
            input_reference: row.input_reference,
            created_by: row.created_by,
            started_at: row.started_at,
            completed_at: row.completed_at,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

/// [`AiTaskRepository`] 的 SQLite 实现。
pub struct SqliteAiTaskRepository {
    pool: Pool<Sqlite>,
}

impl SqliteAiTaskRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl AiTaskRepository for SqliteAiTaskRepository {
    fn create(
        &self,
        new: NewAiTask,
    ) -> impl Future<Output = Result<AiTaskRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, TaskRow>(
                r#"
                INSERT INTO ai_tasks (
                    id, task_name, task_type, connection_type, provider_id, model_id, client_id,
                    source_module, source_object_type, source_object_id, related_project_id,
                    task_status, priority, input_summary, input_reference, created_by
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.task_name)
            .bind(new.task_type)
            .bind(new.connection_type)
            .bind(new.provider_id)
            .bind(new.model_id)
            .bind(new.client_id)
            .bind(new.source_module)
            .bind(new.source_object_type)
            .bind(new.source_object_id)
            .bind(new.related_project_id)
            .bind(new.status.as_str())
            .bind(new.priority)
            .bind(new.input_summary)
            .bind(new.input_reference)
            .bind(new.created_by)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, TaskRow>(
                r#"
                SELECT * FROM ai_tasks WHERE id = ?
                "#,
            )
            .bind(id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn update_status(
        &self,
        id: &str,
        status: AiTaskStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_tasks
                SET task_status = ?, updated_at = CURRENT_TIMESTAMP
                WHERE id = ?
                "#,
            )
            .bind(status.as_str())
            .bind(id)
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
