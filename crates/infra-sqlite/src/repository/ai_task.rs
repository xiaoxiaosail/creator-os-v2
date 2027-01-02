//! AI 任务仓储的 SQLite 适配器（docs/04 V1.2.5、docs/07 §5.14–5.17、docs/10 §8.1）。

use std::future::Future;

use domain::repository::{
    AiTaskArtifactRecord, AiTaskListFilter, AiTaskRecord, AiTaskRepository, AiTaskRunRecord,
    NewAiTask, NewAiTaskArtifact, NewAiTaskRun, NewTaskApproval, TaskApprovalRecord,
};
use domain::status::{AiTaskRunStatus, AiTaskStatus, ArtifactReviewStatus, TaskApprovalStatus};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;
use sqlx::{AssertSqlSafe, Pool, Sqlite};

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

#[derive(Debug, sqlx::FromRow)]
struct RunRow {
    id: String,
    ai_task_id: String,
    run_number: i32,
    connection_snapshot_json: Option<String>,
    input_snapshot_json: Option<String>,
    output_snapshot_json: Option<String>,
    execution_status: String,
    idempotency_key: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    error_code: Option<String>,
    error_message: Option<String>,
    created_at: String,
}

impl TryFrom<RunRow> for AiTaskRunRecord {
    type Error = AppError;

    fn try_from(row: RunRow) -> Result<Self, Self::Error> {
        let execution_status =
            AiTaskRunStatus::from_code(&row.execution_status).ok_or_else(|| {
                AppError::new(
                    ErrorCode::INVALID_STATE,
                    format!("unknown ai task run status: {}", row.execution_status),
                    None,
                    TraceId::generate(),
                )
            })?;
        Ok(Self {
            id: row.id,
            ai_task_id: row.ai_task_id,
            run_number: row.run_number,
            connection_snapshot_json: row.connection_snapshot_json,
            input_snapshot_json: row.input_snapshot_json,
            output_snapshot_json: row.output_snapshot_json,
            execution_status,
            idempotency_key: row.idempotency_key,
            started_at: row.started_at,
            completed_at: row.completed_at,
            error_code: row.error_code,
            error_message: row.error_message,
            created_at: row.created_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ArtifactRow {
    id: String,
    ai_task_run_id: String,
    artifact_type: String,
    artifact_reference: String,
    artifact_version: Option<String>,
    target_object_type: Option<String>,
    target_object_id: Option<String>,
    review_status: String,
    created_at: String,
}

impl TryFrom<ArtifactRow> for AiTaskArtifactRecord {
    type Error = AppError;

    fn try_from(row: ArtifactRow) -> Result<Self, Self::Error> {
        let review_status =
            ArtifactReviewStatus::from_code(&row.review_status).ok_or_else(|| {
                AppError::new(
                    ErrorCode::INVALID_STATE,
                    format!("unknown artifact review status: {}", row.review_status),
                    None,
                    TraceId::generate(),
                )
            })?;
        Ok(Self {
            id: row.id,
            ai_task_run_id: row.ai_task_run_id,
            artifact_type: row.artifact_type,
            artifact_reference: row.artifact_reference,
            artifact_version: row.artifact_version,
            target_object_type: row.target_object_type,
            target_object_id: row.target_object_id,
            review_status,
            created_at: row.created_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ApprovalRow {
    id: String,
    ai_task_run_id: String,
    reviewer_id: Option<String>,
    approval_status: String,
    review_comment: Option<String>,
    reviewed_at: Option<String>,
    created_at: String,
}

impl TryFrom<ApprovalRow> for TaskApprovalRecord {
    type Error = AppError;

    fn try_from(row: ApprovalRow) -> Result<Self, Self::Error> {
        let approval_status =
            TaskApprovalStatus::from_code(&row.approval_status).ok_or_else(|| {
                AppError::new(
                    ErrorCode::INVALID_STATE,
                    format!("unknown task approval status: {}", row.approval_status),
                    None,
                    TraceId::generate(),
                )
            })?;
        Ok(Self {
            id: row.id,
            ai_task_run_id: row.ai_task_run_id,
            reviewer_id: row.reviewer_id,
            approval_status,
            review_comment: row.review_comment,
            reviewed_at: row.reviewed_at,
            created_at: row.created_at,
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

    fn update_task_completed(
        &self,
        id: &str,
        status: AiTaskStatus,
        completed_at: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_tasks
                SET task_status = ?, completed_at = ?, updated_at = CURRENT_TIMESTAMP
                WHERE id = ?
                "#,
            )
            .bind(status.as_str())
            .bind(completed_at)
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

    fn list(
        &self,
        filter: &AiTaskListFilter,
        page: &ValidatedPage,
    ) -> impl Future<Output = Result<PageResult<AiTaskRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let filter = filter.clone();
        async move {
            let mut where_clause = String::from("WHERE 1 = 1");
            if filter.task_status.is_some() {
                where_clause.push_str(" AND task_status = ?");
            }
            if filter.task_type.is_some() {
                where_clause.push_str(" AND task_type = ?");
            }
            if filter.related_project_id.is_some() {
                where_clause.push_str(" AND related_project_id = ?");
            }

            let count_sql = format!("SELECT COUNT(*) FROM ai_tasks {where_clause}");
            let mut count_query = sqlx::query_as::<_, (i64,)>(AssertSqlSafe(count_sql));
            if let Some(status) = &filter.task_status {
                count_query = count_query.bind(status.as_str());
            }
            if let Some(task_type) = &filter.task_type {
                count_query = count_query.bind(task_type.as_str());
            }
            if let Some(project) = &filter.related_project_id {
                count_query = count_query.bind(project.as_str());
            }
            let count_row = count_query
                .fetch_one(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            let offset = ((page.page - 1) * page.page_size) as i64;
            let list_sql = format!(
                r#"
                SELECT * FROM ai_tasks {where_clause}
                ORDER BY created_at DESC, id DESC
                LIMIT ? OFFSET ?
                "#
            );
            let mut select_query = sqlx::query_as::<_, TaskRow>(AssertSqlSafe(list_sql));
            if let Some(status) = &filter.task_status {
                select_query = select_query.bind(status.as_str());
            }
            if let Some(task_type) = &filter.task_type {
                select_query = select_query.bind(task_type.as_str());
            }
            if let Some(project) = &filter.related_project_id {
                select_query = select_query.bind(project.as_str());
            }
            let rows = select_query
                .bind(page.page_size)
                .bind(offset)
                .fetch_all(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            let items = rows
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(PageResult {
                items,
                total: u32::try_from(count_row.0).unwrap_or(u32::MAX),
                page: page.page,
                page_size: page.page_size,
            })
        }
    }

    fn list_visible(
        &self,
        client_id: &str,
        filter: &AiTaskListFilter,
        page: &ValidatedPage,
    ) -> impl Future<Output = Result<PageResult<AiTaskRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let client_id = client_id.to_owned();
        let filter = filter.clone();
        async move {
            let mut where_clause = String::from(
                "WHERE connection_type = 'external_mcp'
                 AND ((task_status = 'submitted' AND client_id IS NULL) OR client_id = ?)",
            );
            if filter.task_status.is_some() {
                where_clause.push_str(" AND task_status = ?");
            }
            if filter.task_type.is_some() {
                where_clause.push_str(" AND task_type = ?");
            }
            if filter.related_project_id.is_some() {
                where_clause.push_str(" AND related_project_id = ?");
            }

            let count_sql = format!("SELECT COUNT(*) FROM ai_tasks {where_clause}");
            let mut count_query = sqlx::query_as::<_, (i64,)>(AssertSqlSafe(count_sql));
            count_query = count_query.bind(&client_id);
            if let Some(status) = &filter.task_status {
                count_query = count_query.bind(status.as_str());
            }
            if let Some(task_type) = &filter.task_type {
                count_query = count_query.bind(task_type.as_str());
            }
            if let Some(project) = &filter.related_project_id {
                count_query = count_query.bind(project.as_str());
            }
            let count_row = count_query
                .fetch_one(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            let offset = ((page.page - 1) * page.page_size) as i64;
            let list_sql = format!(
                r#"
                SELECT * FROM ai_tasks {where_clause}
                ORDER BY updated_at DESC, id DESC
                LIMIT ? OFFSET ?
                "#
            );
            let mut select_query = sqlx::query_as::<_, TaskRow>(AssertSqlSafe(list_sql));
            select_query = select_query.bind(&client_id);
            if let Some(status) = &filter.task_status {
                select_query = select_query.bind(status.as_str());
            }
            if let Some(task_type) = &filter.task_type {
                select_query = select_query.bind(task_type.as_str());
            }
            if let Some(project) = &filter.related_project_id {
                select_query = select_query.bind(project.as_str());
            }
            let rows = select_query
                .bind(page.page_size)
                .bind(offset)
                .fetch_all(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            let items = rows
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(PageResult {
                items,
                total: u32::try_from(count_row.0).unwrap_or(u32::MAX),
                page: page.page,
                page_size: page.page_size,
            })
        }
    }

    fn find_visible(
        &self,
        id: &str,
        client_id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let client_id = client_id.to_owned();
        async move {
            let row = sqlx::query_as::<_, TaskRow>(
                r#"
                SELECT * FROM ai_tasks
                WHERE id = ?
                  AND connection_type = 'external_mcp'
                  AND ((task_status = 'submitted' AND client_id IS NULL) OR client_id = ?)
                "#,
            )
            .bind(id)
            .bind(&client_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn claim(
        &self,
        id: &str,
        client_id: &str,
        now: &str,
    ) -> impl Future<Output = Result<u32, AppError>> + Send {
        let pool = self.pool.clone();
        let client_id = client_id.to_owned();
        let now = now.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_tasks
                SET task_status = 'running', client_id = ?, started_at = ?, updated_at = CURRENT_TIMESTAMP
                WHERE id = ?
                  AND task_status = 'submitted'
                  AND (client_id IS NULL OR client_id = ?)
                "#,
            )
            .bind(&client_id)
            .bind(&now)
            .bind(id)
            .bind(&client_id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(result.rows_affected() as u32)
        }
    }

    fn next_run_number(
        &self,
        ai_task_id: &str,
    ) -> impl Future<Output = Result<i32, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row: (Option<i32>,) = sqlx::query_as(
                r#"
                SELECT COALESCE(MAX(run_number), 0) FROM ai_task_runs WHERE ai_task_id = ?
                "#,
            )
            .bind(ai_task_id)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;
            Ok(row.0.unwrap_or(0) + 1)
        }
    }

    fn create_run(
        &self,
        new: NewAiTaskRun,
    ) -> impl Future<Output = Result<AiTaskRunRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, RunRow>(
                r#"
                INSERT INTO ai_task_runs (
                    id, ai_task_id, run_number, connection_snapshot_json, input_snapshot_json,
                    output_snapshot_json, execution_status, idempotency_key, started_at
                ) VALUES (?, ?, ?, ?, ?, NULL, ?, ?, ?)
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.ai_task_id)
            .bind(new.run_number)
            .bind(new.connection_snapshot_json)
            .bind(new.input_snapshot_json)
            .bind(new.execution_status.as_str())
            .bind(new.idempotency_key)
            .bind(new.started_at)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn find_run(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRunRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, RunRow>(
                r#"
                SELECT * FROM ai_task_runs WHERE id = ?
                "#,
            )
            .bind(id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn find_run_by_idempotency(
        &self,
        ai_task_id: &str,
        idempotency_key: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRunRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, RunRow>(
                r#"
                SELECT * FROM ai_task_runs
                WHERE ai_task_id = ? AND idempotency_key = ?
                "#,
            )
            .bind(ai_task_id)
            .bind(idempotency_key)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn update_run(
        &self,
        id: &str,
        status: AiTaskRunStatus,
        error_code: Option<&str>,
        error_message: Option<&str>,
        output_snapshot_json: Option<&str>,
        completed_at: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_task_runs
                SET execution_status = ?, error_code = ?, error_message = ?,
                    output_snapshot_json = ?, completed_at = ?
                WHERE id = ?
                "#,
            )
            .bind(status.as_str())
            .bind(error_code)
            .bind(error_message)
            .bind(output_snapshot_json)
            .bind(completed_at)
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

    fn latest_run(
        &self,
        ai_task_id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRunRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, RunRow>(
                r#"
                SELECT * FROM ai_task_runs
                WHERE ai_task_id = ?
                ORDER BY run_number DESC
                LIMIT 1
                "#,
            )
            .bind(ai_task_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn create_artifact(
        &self,
        new: NewAiTaskArtifact,
    ) -> impl Future<Output = Result<AiTaskArtifactRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, ArtifactRow>(
                r#"
                INSERT INTO ai_task_artifacts (
                    id, ai_task_run_id, artifact_type, artifact_reference, artifact_version,
                    target_object_type, target_object_id, review_status
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.ai_task_run_id)
            .bind(new.artifact_type)
            .bind(new.artifact_reference)
            .bind(new.artifact_version)
            .bind(new.target_object_type)
            .bind(new.target_object_id)
            .bind(new.review_status.as_str())
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn list_artifacts(
        &self,
        ai_task_run_id: &str,
    ) -> impl Future<Output = Result<Vec<AiTaskArtifactRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let rows = sqlx::query_as::<_, ArtifactRow>(
                r#"
                SELECT * FROM ai_task_artifacts
                WHERE ai_task_run_id = ?
                ORDER BY created_at DESC, id DESC
                "#,
            )
            .bind(ai_task_run_id)
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            rows.into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>, _>>()
        }
    }

    fn find_artifact(
        &self,
        artifact_id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskArtifactRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let artifact_id = artifact_id.to_owned();
        async move {
            let row = sqlx::query_as::<_, ArtifactRow>(
                r#"
                SELECT * FROM ai_task_artifacts
                WHERE id = ?
                "#,
            )
            .bind(artifact_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn create_task_approval(
        &self,
        new: NewTaskApproval,
    ) -> impl Future<Output = Result<TaskApprovalRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, ApprovalRow>(
                r#"
                INSERT INTO ai_task_approvals (
                    id, ai_task_run_id, reviewer_id, approval_status, review_comment, reviewed_at
                ) VALUES (?, ?, ?, ?, ?, ?)
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.ai_task_run_id)
            .bind(new.reviewer_id)
            .bind(new.approval_status.as_str())
            .bind(new.review_comment)
            .bind(new.reviewed_at)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn latest_task_approval(
        &self,
        ai_task_run_id: &str,
    ) -> impl Future<Output = Result<Option<TaskApprovalRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let ai_task_run_id = ai_task_run_id.to_owned();
        async move {
            let row = sqlx::query_as::<_, ApprovalRow>(
                r#"
                SELECT * FROM ai_task_approvals
                WHERE ai_task_run_id = ?
                ORDER BY created_at DESC, id DESC
                LIMIT 1
                "#,
            )
            .bind(ai_task_run_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn update_artifact_review(
        &self,
        artifact_id: &str,
        status: ArtifactReviewStatus,
    ) -> impl Future<Output = Result<u32, AppError>> + Send {
        let pool = self.pool.clone();
        let artifact_id = artifact_id.to_owned();
        let status = status.as_str().to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE ai_task_artifacts
                SET review_status = ?
                WHERE id = ?
                "#,
            )
            .bind(status)
            .bind(artifact_id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(result.rows_affected() as u32)
        }
    }
}
