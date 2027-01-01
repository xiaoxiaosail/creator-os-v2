//! 制作记录 / 版本仓储的 SQLite 适配器（实现 `domain::production` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，适配器把底层
//! 约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::production::{
    ProductionRecord, ProductionRecordListQuery, ProductionRepository, ProductionStatus,
    ProductionType, ProductionVersion, ProductionVersionType,
};
use shared::error::AppError;

use crate::account::map_sqlx;

const RECORD_COLUMNS: &str = "
    id, project_id, production_type, production_status, shooting_date, location,
    needs_retake, duration_ms, cost_minor, currency_code, notes, started_at, completed_at,
    created_by, created_at, updated_at
";

const VERSION_COLUMNS: &str = "
    id, production_record_id, asset_id, version_number, version_type, change_summary,
    restored_from_version_id, created_by, created_at
";

/// 制作记录 + 版本 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteProductionRepository {
    pool: SqlitePool,
}

impl SqliteProductionRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ProductionRepository for SqliteProductionRepository {
    async fn create_record(&self, record: &ProductionRecord) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO production_records
                (id, project_id, production_type, production_status, shooting_date, location,
                 needs_retake, duration_ms, cost_minor, currency_code, notes, started_at,
                 completed_at, created_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&record.id)
        .bind(&record.project_id)
        .bind(record.production_type.as_str())
        .bind(record.production_status.as_str())
        .bind(&record.shooting_date)
        .bind(&record.location)
        .bind(record.needs_retake as i64)
        .bind(record.duration_ms)
        .bind(record.cost_minor)
        .bind(&record.currency_code)
        .bind(&record.notes)
        .bind(&record.started_at)
        .bind(&record.completed_at)
        .bind(&record.created_by)
        .bind(&record.created_at)
        .bind(&record.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_record(&self, id: &str) -> Result<Option<ProductionRecord>, AppError> {
        let sql = format!("SELECT {RECORD_COLUMNS} FROM production_records WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_record(&r)).transpose()
    }

    async fn list_records(
        &self,
        query: &ProductionRecordListQuery,
    ) -> Result<Vec<ProductionRecord>, AppError> {
        let where_sql = query
            .project_id
            .as_ref()
            .map(|_| "WHERE project_id = ?")
            .unwrap_or_default();
        let sql = format!(
            "SELECT {RECORD_COLUMNS} FROM production_records {where_sql}
             ORDER BY updated_at DESC, id ASC"
        );
        let mut q = sqlx::query(AssertSqlSafe(sql));
        if let Some(project_id) = &query.project_id {
            q = q.bind(project_id);
        }
        let rows = q.fetch_all(&self.pool).await.map_err(map_sqlx)?;
        rows.iter().map(row_to_record).collect()
    }

    async fn update_record(&self, record: &ProductionRecord) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE production_records SET
                production_type = ?, production_status = ?, shooting_date = ?, location = ?,
                needs_retake = ?, duration_ms = ?, cost_minor = ?, currency_code = ?, notes = ?,
                started_at = ?, completed_at = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(record.production_type.as_str())
        .bind(record.production_status.as_str())
        .bind(&record.shooting_date)
        .bind(&record.location)
        .bind(record.needs_retake as i64)
        .bind(record.duration_ms)
        .bind(record.cost_minor)
        .bind(&record.currency_code)
        .bind(&record.notes)
        .bind(&record.started_at)
        .bind(&record.completed_at)
        .bind(&record.updated_at)
        .bind(&record.id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn next_version_number(&self, record_id: &str) -> Result<i64, AppError> {
        let row = sqlx::query(
            "SELECT COALESCE(MAX(version_number), 0) + 1 FROM production_versions
             WHERE production_record_id = ?",
        )
        .bind(record_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx)?;
        row.try_get::<i64, _>(0).map_err(map_sqlx)
    }

    async fn add_version(&self, version: &ProductionVersion) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO production_versions
                (id, production_record_id, asset_id, version_number, version_type,
                 change_summary, restored_from_version_id, created_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&version.id)
        .bind(&version.production_record_id)
        .bind(&version.asset_id)
        .bind(version.version_number)
        .bind(version.version_type.as_str())
        .bind(&version.change_summary)
        .bind(&version.restored_from_version_id)
        .bind(&version.created_by)
        .bind(&version.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_version(&self, id: &str) -> Result<Option<ProductionVersion>, AppError> {
        let sql = format!("SELECT {VERSION_COLUMNS} FROM production_versions WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_version(&r)).transpose()
    }

    async fn list_versions(&self, record_id: &str) -> Result<Vec<ProductionVersion>, AppError> {
        let sql = format!(
            "SELECT {VERSION_COLUMNS} FROM production_versions
             WHERE production_record_id = ? ORDER BY version_number ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(record_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_version).collect()
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn row_to_record(row: &SqliteRow) -> Result<ProductionRecord, AppError> {
    let production_type: String = row.try_get("production_type").map_err(map_sqlx)?;
    let production_status: String = row.try_get("production_status").map_err(map_sqlx)?;
    let needs_retake: i64 = row.try_get("needs_retake").map_err(map_sqlx)?;
    Ok(ProductionRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        production_type: ProductionType::from_code(&production_type)
            .unwrap_or(ProductionType::Shooting),
        production_status: ProductionStatus::from_code(&production_status)
            .unwrap_or(ProductionStatus::Planned),
        shooting_date: row.try_get("shooting_date").map_err(map_sqlx)?,
        location: row.try_get("location").map_err(map_sqlx)?,
        needs_retake: needs_retake != 0,
        duration_ms: row.try_get("duration_ms").map_err(map_sqlx)?,
        cost_minor: row.try_get("cost_minor").map_err(map_sqlx)?,
        currency_code: row.try_get("currency_code").map_err(map_sqlx)?,
        notes: row.try_get("notes").map_err(map_sqlx)?,
        started_at: row.try_get("started_at").map_err(map_sqlx)?,
        completed_at: row.try_get("completed_at").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_version(row: &SqliteRow) -> Result<ProductionVersion, AppError> {
    let version_type: String = row.try_get("version_type").map_err(map_sqlx)?;
    Ok(ProductionVersion {
        id: row.try_get("id").map_err(map_sqlx)?,
        production_record_id: row.try_get("production_record_id").map_err(map_sqlx)?,
        asset_id: row.try_get("asset_id").map_err(map_sqlx)?,
        version_number: row.try_get("version_number").map_err(map_sqlx)?,
        version_type: ProductionVersionType::from_code(&version_type)
            .unwrap_or(ProductionVersionType::Edit),
        change_summary: row.try_get("change_summary").map_err(map_sqlx)?,
        restored_from_version_id: row.try_get("restored_from_version_id").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
