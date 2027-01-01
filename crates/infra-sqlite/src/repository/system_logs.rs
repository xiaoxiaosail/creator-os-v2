//! SQLite adapter for system logs (`system_logs`, docs/04 §5.14, docs/16 §9.2).

use std::sync::Arc;

use sqlx::{Row, SqlitePool};

use domain::port::SystemLogRepository;
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::redact::redact_json;
use shared::system::SystemLogEntry;
use shared::trace::TraceId;

use crate::error::SqliteError;

const KNOWN_LEVELS: [&str; 5] = ["trace", "debug", "info", "warn", "error"];

/// System log read repository backed by the SQLite pool.
pub struct SqliteSystemLogRepository {
    pool: Arc<SqlitePool>,
}

impl SqliteSystemLogRepository {
    pub fn new(pool: Arc<SqlitePool>) -> Self {
        Self { pool }
    }
}

impl SystemLogRepository for SqliteSystemLogRepository {
    async fn list(
        &self,
        level: Option<&str>,
        page: &ValidatedPage,
    ) -> Result<PageResult<SystemLogEntry>, AppError> {
        let level = level.map(|l| l.trim().to_lowercase());
        if let Some(level) = &level {
            if !KNOWN_LEVELS.contains(&level.as_str()) {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "日志级别不合法",
                    Some(serde_json::json!({ "field": "level", "level": level })),
                    TraceId::generate(),
                ));
            }
        }

        let total: i64 = match &level {
            Some(level) => {
                sqlx::query_scalar("SELECT COUNT(*) FROM system_logs WHERE log_level = ?")
                    .bind(level)
                    .fetch_one(&*self.pool)
                    .await
                    .map_err(SqliteError::Access)?
            }
            None => sqlx::query_scalar("SELECT COUNT(*) FROM system_logs")
                .fetch_one(&*self.pool)
                .await
                .map_err(SqliteError::Access)?,
        };

        let select_sql = match &level {
            Some(_) => {
                "SELECT id, log_level, module_name, event_code, message, context_json, created_at
                 FROM system_logs
                 WHERE log_level = ?
                 ORDER BY created_at DESC, id DESC
                 LIMIT ? OFFSET ?"
            }
            None => {
                "SELECT id, log_level, module_name, event_code, message, context_json, created_at
                 FROM system_logs
                 ORDER BY created_at DESC, id DESC
                 LIMIT ? OFFSET ?"
            }
        };
        let offset = ((page.page - 1) * page.page_size) as i64;
        let mut select_query = sqlx::query(select_sql);
        if let Some(level) = level.as_deref() {
            select_query = select_query.bind(level);
        }
        let rows = select_query
            .bind(page.page_size)
            .bind(offset)
            .fetch_all(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let raw_context: Option<String> =
                row.try_get("context_json").map_err(SqliteError::Access)?;
            let context = raw_context
                .as_deref()
                .and_then(|raw| serde_json::from_str(raw).ok())
                .map(|v| redact_json(&v));
            items.push(SystemLogEntry {
                id: row.try_get("id").map_err(SqliteError::Access)?,
                log_level: row.try_get("log_level").map_err(SqliteError::Access)?,
                module_name: row.try_get("module_name").map_err(SqliteError::Access)?,
                event_code: row.try_get("event_code").map_err(SqliteError::Access)?,
                message: row.try_get("message").map_err(SqliteError::Access)?,
                context,
                created_at: row.try_get("created_at").map_err(SqliteError::Access)?,
            });
        }

        Ok(PageResult {
            items,
            total: total as u32,
            page: page.page,
            page_size: page.page_size,
        })
    }
}
