//! 模型路由仓储 SQLite 适配器（docs/08 §7；docs/04 V1.2.5 `ai_model_routes`）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，底层约束错误映射为
//! shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use std::future::Future;

use domain::route::{ModelRouteRecord, ModelRouteRepository, NewRoute, RouteStatus, UpdateRoute};
use shared::error::{AppError, ErrorCode};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::account::map_sqlx;

#[derive(Debug, sqlx::FromRow)]
struct RouteRow {
    id: String,
    route_code: String,
    task_type: String,
    purpose: String,
    provider_id: String,
    model_id: String,
    priority: i64,
    is_default: i64,
    route_config_json: Option<String>,
    status: String,
    created_at: String,
    updated_at: String,
}

impl TryFrom<RouteRow> for ModelRouteRecord {
    type Error = AppError;

    fn try_from(row: RouteRow) -> Result<Self, Self::Error> {
        let status = RouteStatus::from_code(&row.status)
            .ok_or_else(|| invalid_state("unknown route status", &row.id))?;
        Ok(Self {
            id: row.id,
            route_code: row.route_code,
            task_type: row.task_type,
            purpose: row.purpose,
            provider_id: row.provider_id,
            model_id: row.model_id,
            priority: row.priority,
            is_default: row.is_default != 0,
            route_config_json: row.route_config_json,
            status,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

fn invalid_state(message: &str, id: &str) -> AppError {
    AppError::new(
        ErrorCode::INVALID_STATE,
        format!("{message}: {id}"),
        None,
        TraceId::generate(),
    )
}

/// [`ModelRouteRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteModelRouteRepository {
    pool: Pool<Sqlite>,
}

impl SqliteModelRouteRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl ModelRouteRepository for SqliteModelRouteRepository {
    fn list_routes(&self) -> impl Future<Output = Result<Vec<ModelRouteRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let rows = sqlx::query_as::<_, RouteRow>(
                r#"
                SELECT id, route_code, task_type, purpose, provider_id, model_id, priority,
                       is_default, route_config_json, status, created_at, updated_at
                FROM ai_model_routes
                ORDER BY priority DESC, route_code ASC
                "#,
            )
            .fetch_all(&pool)
            .await
            .map_err(map_sqlx)?;
            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn find_route(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<ModelRouteRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let row = sqlx::query_as::<_, RouteRow>(
                r#"
                SELECT id, route_code, task_type, purpose, provider_id, model_id, priority,
                       is_default, route_config_json, status, created_at, updated_at
                FROM ai_model_routes WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;
            row.map(TryInto::try_into).transpose()
        }
    }

    fn find_route_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<ModelRouteRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let code = code.to_owned();
        async move {
            let row = sqlx::query_as::<_, RouteRow>(
                r#"
                SELECT id, route_code, task_type, purpose, provider_id, model_id, priority,
                       is_default, route_config_json, status, created_at, updated_at
                FROM ai_model_routes WHERE route_code = ?1
                "#,
            )
            .bind(&code)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;
            row.map(TryInto::try_into).transpose()
        }
    }

    fn create_route(
        &self,
        cmd: NewRoute,
    ) -> impl Future<Output = Result<ModelRouteRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let now = current_timestamp_iso();
            sqlx::query(
                r#"
                INSERT INTO ai_model_routes (
                    id, route_code, task_type, purpose, provider_id, model_id, priority,
                    is_default, route_config_json, status, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(&cmd.id)
            .bind(&cmd.route_code)
            .bind(&cmd.task_type)
            .bind(&cmd.purpose)
            .bind(&cmd.provider_id)
            .bind(&cmd.model_id)
            .bind(cmd.priority)
            .bind(i64::from(cmd.is_default))
            .bind(&cmd.route_config_json)
            .bind(cmd.status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;

            sqlx::query_as::<_, RouteRow>(
                r#"
                SELECT id, route_code, task_type, purpose, provider_id, model_id, priority,
                       is_default, route_config_json, status, created_at, updated_at
                FROM ai_model_routes WHERE id = ?1
                "#,
            )
            .bind(&cmd.id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?
            .map(TryInto::try_into)
            .transpose()?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
        }
    }

    fn update_route(
        &self,
        id: &str,
        cmd: UpdateRoute,
    ) -> impl Future<Output = Result<ModelRouteRecord, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let now = current_timestamp_iso();
            let purpose_present = i64::from(cmd.purpose.is_some());
            let purpose = cmd.purpose.and_then(|value| value);
            let is_default_present = i64::from(cmd.is_default.is_some());
            let is_default = i64::from(cmd.is_default.unwrap_or(false));
            let config_present = i64::from(cmd.route_config_json.is_some());
            let route_config_json = cmd.route_config_json.and_then(|value| value);
            let status = cmd.status.map(|value| value.as_str().to_owned());

            sqlx::query(
                r#"
                UPDATE ai_model_routes SET
                    purpose = CASE WHEN ?2 = 1 THEN ?3 ELSE purpose END,
                    provider_id = COALESCE(?4, provider_id),
                    model_id = COALESCE(?5, model_id),
                    priority = COALESCE(?6, priority),
                    is_default = CASE WHEN ?7 = 1 THEN ?8 ELSE is_default END,
                    route_config_json = CASE WHEN ?9 = 1 THEN ?10 ELSE route_config_json END,
                    status = COALESCE(?11, status),
                    updated_at = ?12
                WHERE id = ?1
                "#,
            )
            .bind(&id)
            .bind(purpose_present)
            .bind(purpose)
            .bind(cmd.provider_id)
            .bind(cmd.model_id)
            .bind(cmd.priority)
            .bind(is_default_present)
            .bind(is_default)
            .bind(config_present)
            .bind(route_config_json)
            .bind(status)
            .bind(&now)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;

            sqlx::query_as::<_, RouteRow>(
                r#"
                SELECT id, route_code, task_type, purpose, provider_id, model_id, priority,
                       is_default, route_config_json, status, created_at, updated_at
                FROM ai_model_routes WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?
            .map(TryInto::try_into)
            .transpose()?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
        }
    }

    fn set_default(
        &self,
        task_type: &str,
        purpose: &str,
        route_id: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let task_type = task_type.to_owned();
        let purpose = purpose.to_owned();
        let route_id = route_id.to_owned();
        async move {
            let now = current_timestamp_iso();
            let mut tx = pool.begin().await.map_err(map_sqlx)?;

            sqlx::query(
                r#"
                UPDATE ai_model_routes
                SET is_default = 0, updated_at = ?2
                WHERE task_type = ?1 AND COALESCE(purpose, '') = ?3 AND status = 'enabled'
                "#,
            )
            .bind(&task_type)
            .bind(&now)
            .bind(&purpose)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;

            let updated = sqlx::query(
                r#"
                UPDATE ai_model_routes
                SET is_default = 1, updated_at = ?2
                WHERE id = ?1
                "#,
            )
            .bind(&route_id)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;

            if updated.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }

            tx.commit().await.map_err(map_sqlx)
        }
    }

    fn find_default(
        &self,
        task_type: &str,
        purpose: &str,
    ) -> impl Future<Output = Result<Option<ModelRouteRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let task_type = task_type.to_owned();
        let purpose = purpose.to_owned();
        async move {
            let row = sqlx::query_as::<_, RouteRow>(
                r#"
                SELECT id, route_code, task_type, purpose, provider_id, model_id, priority,
                       is_default, route_config_json, status, created_at, updated_at
                FROM ai_model_routes
                WHERE task_type = ?1 AND COALESCE(purpose, '') = ?2
                  AND is_default = 1 AND status = 'enabled'
                LIMIT 1
                "#,
            )
            .bind(&task_type)
            .bind(&purpose)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;
            row.map(TryInto::try_into).transpose()
        }
    }

    fn attach_run_snapshot(
        &self,
        run_id: &str,
        snapshot_json: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let run_id = run_id.to_owned();
        let snapshot_json = snapshot_json.to_owned();
        async move {
            let updated = sqlx::query(
                r#"
                UPDATE ai_task_runs
                SET connection_snapshot_json = ?2
                WHERE id = ?1 AND connection_snapshot_json IS NULL
                "#,
            )
            .bind(&run_id)
            .bind(&snapshot_json)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;
            if updated.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }
}
