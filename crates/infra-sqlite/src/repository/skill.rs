//! Skills 仓储的 SQLite 适配器（docs/11 §2.1–2.4、docs/04 V1.2.5 `skills` 表）。

use std::future::Future;

use domain::repository::{SeedSkill, SkillRecord, SkillRepository};
use domain::status::SkillStatus;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct SkillRow {
    id: String,
    skill_code: String,
    skill_name: String,
    skill_version: String,
    status: String,
    description: Option<String>,
    applicable_task_types_json: Option<String>,
    applicable_scope_json: Option<String>,
    content: String,
    content_hash: String,
    input_schema_json: Option<String>,
    output_schema_json: Option<String>,
    required_resources_json: Option<String>,
    allowed_tools_json: Option<String>,
    changelog: Option<String>,
    created_by: Option<String>,
    created_at: String,
}

impl TryFrom<SkillRow> for SkillRecord {
    type Error = AppError;

    fn try_from(row: SkillRow) -> Result<Self, Self::Error> {
        let status = SkillStatus::from_code(&row.status).ok_or_else(|| {
            AppError::new(
                ErrorCode::INVALID_STATE,
                format!("unknown skill status: {}", row.status),
                None,
                TraceId::generate(),
            )
        })?;
        Ok(Self {
            id: row.id,
            skill_code: row.skill_code,
            skill_name: row.skill_name,
            skill_version: row.skill_version,
            status,
            description: row.description,
            applicable_task_types_json: row.applicable_task_types_json,
            applicable_scope_json: row.applicable_scope_json,
            content: row.content,
            content_hash: row.content_hash,
            input_schema_json: row.input_schema_json,
            output_schema_json: row.output_schema_json,
            required_resources_json: row.required_resources_json,
            allowed_tools_json: row.allowed_tools_json,
            changelog: row.changelog,
            created_by: row.created_by,
            created_at: row.created_at,
        })
    }
}

/// [`SkillRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteSkillRepository {
    pool: Pool<Sqlite>,
}

impl SqliteSkillRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl SkillRepository for SqliteSkillRepository {
    fn list(&self) -> impl Future<Output = Result<Vec<SkillRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let rows = sqlx::query_as::<_, SkillRow>(
                r#"
                SELECT * FROM skills
                ORDER BY skill_code ASC, skill_version DESC
                "#,
            )
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn find_by_code(
        &self,
        code: &str,
        version: Option<&str>,
    ) -> impl Future<Output = Result<Option<SkillRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let code = code.to_owned();
        let version = version.map(|v| v.to_owned());
        async move {
            let row = sqlx::query_as::<_, SkillRow>(
                r#"
                SELECT * FROM skills
                WHERE skill_code = ?1
                  AND (?2 IS NULL OR skill_version = ?2)
                  AND status = 'enabled'
                ORDER BY skill_version DESC
                LIMIT 1
                "#,
            )
            .bind(&code)
            .bind(version.as_deref())
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn find_any_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<SkillRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let code = code.to_owned();
        async move {
            let row = sqlx::query_as::<_, SkillRow>(
                r#"
                SELECT * FROM skills
                WHERE skill_code = ?1
                ORDER BY skill_version DESC
                LIMIT 1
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
        seeds: &[SeedSkill],
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let seeds = seeds.to_owned();
        async move {
            for seed in seeds {
                sqlx::query(
                    r#"
                    INSERT INTO skills (
                        id, skill_code, skill_name, skill_version, status, description,
                        applicable_task_types_json, applicable_scope_json, content, content_hash,
                        input_schema_json, output_schema_json, required_resources_json,
                        allowed_tools_json, changelog, created_by
                    ) VALUES (?, ?, ?, ?, 'enabled', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    ON CONFLICT(skill_code, skill_version) DO NOTHING
                    "#,
                )
                .bind(new_uuid())
                .bind(&seed.skill_code)
                .bind(&seed.skill_name)
                .bind(&seed.skill_version)
                .bind(&seed.description)
                .bind(&seed.applicable_task_types_json)
                .bind(&seed.applicable_scope_json)
                .bind(&seed.content)
                .bind(&seed.content_hash)
                .bind(&seed.input_schema_json)
                .bind(&seed.output_schema_json)
                .bind(&seed.required_resources_json)
                .bind(&seed.allowed_tools_json)
                .bind(&seed.changelog)
                .bind(&seed.created_by)
                .execute(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;
            }
            Ok(())
        }
    }

    fn update_status(
        &self,
        id: &str,
        status: SkillStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let status = status.as_str().to_owned();
        async move {
            sqlx::query(
                r#"
                UPDATE skills SET status = ?1 WHERE id = ?2
                "#,
            )
            .bind(&status)
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;
            Ok(())
        }
    }
}
