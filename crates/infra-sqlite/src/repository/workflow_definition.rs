//! 工作流定义仓储的 SQLite 适配器（docs/10 §2.3、§4.1）。

use std::future::Future;

use domain::repository::{
    SeedWorkflowDefinition, WorkflowDefinitionRecord, WorkflowDefinitionRepository,
};
use domain::status::WorkflowDefinitionStatus;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct DefinitionRow {
    id: String,
    workflow_code: String,
    workflow_name: String,
    workflow_version: String,
    definition_json: String,
    status: String,
    created_at: String,
}

impl TryFrom<DefinitionRow> for WorkflowDefinitionRecord {
    type Error = AppError;

    fn try_from(row: DefinitionRow) -> Result<Self, Self::Error> {
        let status = WorkflowDefinitionStatus::from_code(&row.status).ok_or_else(|| {
            AppError::new(
                ErrorCode::INVALID_STATE,
                format!("unknown workflow definition status: {}", row.status),
                None,
                TraceId::generate(),
            )
        })?;
        Ok(Self {
            id: row.id,
            workflow_code: row.workflow_code,
            workflow_name: row.workflow_name,
            workflow_version: row.workflow_version,
            definition_json: row.definition_json,
            status,
            created_at: row.created_at,
        })
    }
}

/// [`WorkflowDefinitionRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteWorkflowDefinitionRepository {
    pool: Pool<Sqlite>,
}

impl SqliteWorkflowDefinitionRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl WorkflowDefinitionRepository for SqliteWorkflowDefinitionRepository {
    fn list_enabled(
        &self,
    ) -> impl Future<Output = Result<Vec<WorkflowDefinitionRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let rows = sqlx::query_as::<_, DefinitionRow>(
                r#"
                SELECT * FROM workflow_definitions
                WHERE status = 'enabled'
                ORDER BY workflow_code ASC
                "#,
            )
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn find_enabled_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<WorkflowDefinitionRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let code = code.to_owned();
        async move {
            let row = sqlx::query_as::<_, DefinitionRow>(
                r#"
                SELECT * FROM workflow_definitions
                WHERE workflow_code = ? AND status = 'enabled'
                "#,
            )
            .bind(&code)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn seed_if_missing(
        &self,
        seeds: &[SeedWorkflowDefinition],
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let seeds = seeds.to_owned();
        async move {
            for seed in seeds {
                sqlx::query(
                    r#"
                    INSERT INTO workflow_definitions (
                        id, workflow_code, workflow_name, workflow_version,
                        definition_json, status
                    ) VALUES (?, ?, ?, ?, ?, 'enabled')
                    ON CONFLICT(workflow_code, workflow_version) DO NOTHING
                    "#,
                )
                .bind(new_uuid())
                .bind(&seed.workflow_code)
                .bind(&seed.workflow_name)
                .bind(&seed.workflow_version)
                .bind(&seed.definition_json)
                .execute(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;
            }
            Ok(())
        }
    }
}
