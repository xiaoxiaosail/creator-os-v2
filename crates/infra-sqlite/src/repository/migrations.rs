//! SQLite adapter for migration records (`database_migrations`, docs/04 §5.14, V1.2.8).

use std::sync::Arc;

use sqlx::{Row, SqlitePool};

use domain::port::MigrationRepository;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};
use shared::system::{DatabaseStatus, MigrationEntry};

use crate::error::SqliteError;
use crate::migrations::DATABASE_ENGINE;

/// Migration record read repository backed by the SQLite pool.
pub struct SqliteMigrationRepository {
    pool: Arc<SqlitePool>,
}

impl SqliteMigrationRepository {
    pub fn new(pool: Arc<SqlitePool>) -> Self {
        Self { pool }
    }
}

impl MigrationRepository for SqliteMigrationRepository {
    async fn list(&self, page: &ValidatedPage) -> Result<PageResult<MigrationEntry>, AppError> {
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM database_migrations")
            .fetch_one(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let offset = ((page.page - 1) * page.page_size) as i64;
        let rows = sqlx::query(
            "SELECT migration_version, migration_name, checksum, applied_at, execution_status,
                    execution_duration_ms, app_version, database_engine
             FROM database_migrations
             ORDER BY migration_version DESC
             LIMIT ? OFFSET ?",
        )
        .bind(page.page_size)
        .bind(offset)
        .fetch_all(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let version: i64 = row
                .try_get("migration_version")
                .map_err(SqliteError::Access)?;
            let duration_ms: i64 = row
                .try_get("execution_duration_ms")
                .map_err(SqliteError::Access)?;
            items.push(MigrationEntry {
                version: version as u32,
                name: row.try_get("migration_name").map_err(SqliteError::Access)?,
                checksum: row.try_get("checksum").map_err(SqliteError::Access)?,
                applied_at: row.try_get("applied_at").map_err(SqliteError::Access)?,
                execution_status: row
                    .try_get("execution_status")
                    .map_err(SqliteError::Access)?,
                execution_duration_ms: duration_ms as u32,
                app_version: row.try_get("app_version").map_err(SqliteError::Access)?,
                database_engine: row
                    .try_get("database_engine")
                    .map_err(SqliteError::Access)?,
            });
        }

        Ok(PageResult {
            items,
            total: total as u32,
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn database_status(&self) -> Result<DatabaseStatus, AppError> {
        let schema_version: Option<i64> = sqlx::query_scalar(
            "SELECT MAX(migration_version) FROM database_migrations WHERE execution_status = 'success'",
        )
        .fetch_one(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        let migration_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM database_migrations")
            .fetch_one(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let failed_migrations: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM database_migrations WHERE execution_status != 'success'",
        )
        .fetch_one(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        Ok(DatabaseStatus {
            engine: DATABASE_ENGINE.to_string(),
            reachable: true,
            schema_version: schema_version.unwrap_or(0) as u32,
            migration_count: migration_count as u32,
            failed_migrations: failed_migrations as u32,
        })
    }
}
