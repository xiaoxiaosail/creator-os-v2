//! 素材导入任务仓储的 SQLite 适配器（实现 `domain::asset_import` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；所有查询参数化，映射错误走 shared 冻结错误码，
//! 对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::asset::AssetMediaType;
use domain::asset_import::{ImportJob, ImportJobRepository, ImportListQuery, ImportStatus};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const JOB_COLUMNS: &str = "
    id, source_path, target_storage_id, asset_id, import_status, progress,
    original_file_name, file_name, file_extension, mime_type, file_size, sha256,
    media_type, thumbnail_relative_path, thumbnail_status, error_message, error_code,
    attempt_count, created_at, completed_at, updated_at
";

fn row_to_job(row: &SqliteRow) -> Result<ImportJob, AppError> {
    let status: String = row.try_get("import_status").map_err(map_sqlx)?;
    let media_type: Option<String> = row.try_get("media_type").map_err(map_sqlx)?;
    Ok(ImportJob {
        id: row.try_get("id").map_err(map_sqlx)?,
        source_path: row.try_get("source_path").map_err(map_sqlx)?,
        target_storage_id: row.try_get("target_storage_id").map_err(map_sqlx)?,
        asset_id: row.try_get("asset_id").map_err(map_sqlx)?,
        status: ImportStatus::from_code(&status).unwrap_or(ImportStatus::Failed),
        progress: i32::try_from(row.try_get::<i64, _>("progress").map_err(map_sqlx)?).unwrap_or(0),
        original_file_name: row.try_get("original_file_name").map_err(map_sqlx)?,
        file_name: row.try_get("file_name").map_err(map_sqlx)?,
        file_extension: row.try_get("file_extension").map_err(map_sqlx)?,
        mime_type: row.try_get("mime_type").map_err(map_sqlx)?,
        file_size: row
            .try_get::<Option<i64>, _>("file_size")
            .map_err(map_sqlx)?,
        sha256: row.try_get("sha256").map_err(map_sqlx)?,
        media_type: media_type.and_then(|m| AssetMediaType::from_code(&m)),
        thumbnail_relative_path: row.try_get("thumbnail_relative_path").map_err(map_sqlx)?,
        thumbnail_status: row.try_get("thumbnail_status").map_err(map_sqlx)?,
        error_message: row.try_get("error_message").map_err(map_sqlx)?,
        error_code: row.try_get("error_code").map_err(map_sqlx)?,
        attempt_count: i32::try_from(row.try_get::<i64, _>("attempt_count").map_err(map_sqlx)?)
            .unwrap_or(1),
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        completed_at: row.try_get("completed_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

/// 导入任务 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteImportJobRepository {
    pool: SqlitePool,
}

impl SqliteImportJobRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ImportJobRepository for SqliteImportJobRepository {
    fn create(
        &self,
        job: &ImportJob,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let job = job.clone();
        async move {
            let sql = format!(
                "INSERT INTO file_import_jobs ({}) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                JOB_COLUMNS
            );
            sqlx::query(AssertSqlSafe(sql))
                .bind(&job.id)
                .bind(&job.source_path)
                .bind(&job.target_storage_id)
                .bind(&job.asset_id)
                .bind(job.status.as_str())
                .bind(i64::from(job.progress))
                .bind(&job.original_file_name)
                .bind(&job.file_name)
                .bind(&job.file_extension)
                .bind(&job.mime_type)
                .bind(job.file_size)
                .bind(&job.sha256)
                .bind(job.media_type.map(|m| m.as_str().to_owned()))
                .bind(&job.thumbnail_relative_path)
                .bind(&job.thumbnail_status)
                .bind(&job.error_message)
                .bind(&job.error_code)
                .bind(i64::from(job.attempt_count))
                .bind(&job.created_at)
                .bind(&job.completed_at)
                .bind(&job.updated_at)
                .execute(&pool)
                .await
                .map_err(map_sqlx)?;
            Ok(())
        }
    }

    fn find_by_id(
        &self,
        id: &str,
    ) -> impl std::future::Future<Output = Result<Option<ImportJob>, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let sql = format!("SELECT {JOB_COLUMNS} FROM file_import_jobs WHERE id = ?");
            let row = sqlx::query(AssertSqlSafe(sql))
                .bind(&id)
                .fetch_optional(&pool)
                .await
                .map_err(map_sqlx)?;
            row.as_ref().map(row_to_job).transpose()
        }
    }

    fn list(
        &self,
        query: &ImportListQuery,
        page: &ValidatedPage,
    ) -> impl std::future::Future<Output = Result<PageResult<ImportJob>, AppError>> + Send {
        let pool = self.pool.clone();
        let status = query.status.map(|s| s.as_str().to_owned());
        let offset = (page.page - 1) * page.page_size;
        async move {
            let (count_sql, list_sql): (&str, &str) = match status.as_deref() {
                Some(_) => (
                    "SELECT COUNT(*) FROM file_import_jobs WHERE import_status = ?",
                    &format!(
                        "SELECT {JOB_COLUMNS} FROM file_import_jobs WHERE import_status = ? \
                         ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?"
                    ),
                ),
                None => (
                    "SELECT COUNT(*) FROM file_import_jobs",
                    &format!(
                        "SELECT {JOB_COLUMNS} FROM file_import_jobs \
                         ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?"
                    ),
                ),
            };
            let count_query = sqlx::query(AssertSqlSafe(count_sql));
            let count_query = match status.as_deref() {
                Some(s) => count_query.bind(s),
                None => count_query,
            };
            let count_row = count_query.fetch_one(&pool).await.map_err(map_sqlx)?;
            let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

            let mut list_query = sqlx::query(AssertSqlSafe(list_sql.to_owned()));
            if let Some(s) = status.as_deref() {
                list_query = list_query.bind(s);
            }
            list_query = list_query
                .bind(i64::from(page.page_size))
                .bind(i64::from(offset));
            let rows = list_query.fetch_all(&pool).await.map_err(map_sqlx)?;
            let items = rows.iter().map(row_to_job).collect::<Result<Vec<_>, _>>()?;
            Ok(PageResult {
                items,
                total: u32::try_from(total).unwrap_or(0),
                page: page.page,
                page_size: page.page_size,
            })
        }
    }

    fn update(
        &self,
        job: &ImportJob,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let job = job.clone();
        async move {
            let sql = "UPDATE file_import_jobs SET
                        source_path = ?, target_storage_id = ?, asset_id = ?, import_status = ?,
                        progress = ?, original_file_name = ?, file_name = ?, file_extension = ?,
                        mime_type = ?, file_size = ?, sha256 = ?, media_type = ?,
                        thumbnail_relative_path = ?, thumbnail_status = ?, error_message = ?,
                        error_code = ?, attempt_count = ?, completed_at = ?, updated_at = ?
                     WHERE id = ?";
            let result = sqlx::query(sql)
                .bind(&job.source_path)
                .bind(&job.target_storage_id)
                .bind(&job.asset_id)
                .bind(job.status.as_str())
                .bind(i64::from(job.progress))
                .bind(&job.original_file_name)
                .bind(&job.file_name)
                .bind(&job.file_extension)
                .bind(&job.mime_type)
                .bind(job.file_size)
                .bind(&job.sha256)
                .bind(job.media_type.map(|m| m.as_str().to_owned()))
                .bind(&job.thumbnail_relative_path)
                .bind(&job.thumbnail_status)
                .bind(&job.error_message)
                .bind(&job.error_code)
                .bind(i64::from(job.attempt_count))
                .bind(&job.completed_at)
                .bind(&job.updated_at)
                .bind(&job.id)
                .execute(&pool)
                .await
                .map_err(map_sqlx)?;

            if result.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }

    fn recover_interrupted(
        &self,
        now: &str,
    ) -> impl std::future::Future<Output = Result<Vec<String>, AppError>> + Send {
        let pool = self.pool.clone();
        let now = now.to_owned();
        async move {
            let rows = sqlx::query(
                "UPDATE file_import_jobs
                 SET import_status = 'pending', progress = 0, updated_at = ?
                 WHERE import_status IN ('copying', 'verifying')
                 RETURNING id",
            )
            .bind(&now)
            .fetch_all(&pool)
            .await
            .map_err(map_sqlx)?;
            let ids = rows
                .iter()
                .map(|r| r.try_get::<String, _>(0).map_err(map_sqlx))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        }
    }
}
