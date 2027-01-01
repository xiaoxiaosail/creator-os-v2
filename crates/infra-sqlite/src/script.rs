//! 文案域仓储的 SQLite 适配器（实现 `domain::script` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键 / 乐观锁由数据库保证，
//! 适配器把底层约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::script::{
    Script, ScriptListQuery, ScriptRepository, ScriptStatus, ScriptVersion, ScriptVersionSource,
};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const SCRIPT_COLUMNS: &str = "
    id, project_id, title, current_version_id, script_status, revision, created_at, updated_at
";

const VERSION_COLUMNS: &str = "
    id, script_id, version_number, title, opening, body, ending, call_to_action,
    publish_caption, plain_text, hashtags_json, version_source, change_summary,
    restored_from_version_id, created_by, created_at
";

/// 文案聚合根 + 不可变版本 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteScriptRepository {
    pool: SqlitePool,
}

impl SqliteScriptRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ScriptRepository for SqliteScriptRepository {
    async fn create(&self, script: &Script) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO scripts
                (id, project_id, title, current_version_id, script_status, revision,
                 created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&script.id)
        .bind(&script.project_id)
        .bind(&script.title)
        .bind(&script.current_version_id)
        .bind(script.script_status.as_str())
        .bind(script.revision)
        .bind(&script.created_at)
        .bind(&script.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Script>, AppError> {
        let sql = format!("SELECT {SCRIPT_COLUMNS} FROM scripts WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_script(&r)).transpose()
    }

    async fn list(
        &self,
        query: &ScriptListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Script>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        if query.project_id.is_some() {
            clauses.push("project_id = ?");
        }
        let where_sql = clauses
            .is_empty()
            .then(String::new)
            .unwrap_or_else(|| format!("WHERE {}", clauses.join(" AND ")));

        let count_sql = format!("SELECT COUNT(*) FROM scripts {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(project_id) = &query.project_id {
            count_q = count_q.bind(project_id);
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {SCRIPT_COLUMNS} FROM scripts {where_sql}
             ORDER BY updated_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(project_id) = &query.project_id {
            list_q = list_q.bind(project_id);
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<Script> = rows.iter().map(row_to_script).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn update_script(
        &self,
        script: &Script,
        expected_revision: i64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE scripts SET
                title = ?, current_version_id = ?, script_status = ?, revision = ?, updated_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(&script.title)
        .bind(&script.current_version_id)
        .bind(script.script_status.as_str())
        .bind(script.revision)
        .bind(&script.updated_at)
        .bind(&script.id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn add_version(&self, version: &ScriptVersion) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO script_versions
                (id, script_id, version_number, title, opening, body, ending, call_to_action,
                 publish_caption, plain_text, hashtags_json, version_source, change_summary,
                 restored_from_version_id, created_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&version.id)
        .bind(&version.script_id)
        .bind(version.version_number)
        .bind(&version.title)
        .bind(&version.opening)
        .bind(&version.body)
        .bind(&version.ending)
        .bind(&version.call_to_action)
        .bind(&version.publish_caption)
        .bind(&version.plain_text)
        .bind(&version.hashtags_json)
        .bind(version.version_source.as_str())
        .bind(&version.change_summary)
        .bind(&version.restored_from_version_id)
        .bind(&version.created_by)
        .bind(&version.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_version(&self, version_id: &str) -> Result<Option<ScriptVersion>, AppError> {
        let sql = format!("SELECT {VERSION_COLUMNS} FROM script_versions WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(version_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_version(&r)).transpose()
    }

    async fn list_versions(&self, script_id: &str) -> Result<Vec<ScriptVersion>, AppError> {
        let sql = format!(
            "SELECT {VERSION_COLUMNS} FROM script_versions
             WHERE script_id = ? ORDER BY version_number ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(script_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        rows.iter().map(row_to_version).collect::<Result<_, _>>()
    }

    async fn next_version_number(&self, script_id: &str) -> Result<i64, AppError> {
        let row = sqlx::query(
            "SELECT COALESCE(MAX(version_number), 0) AS next FROM script_versions
             WHERE script_id = ?",
        )
        .bind(script_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx)?;
        let max: i64 = row.try_get("next").map_err(map_sqlx)?;
        Ok(max + 1)
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn corrupt(trace: &TraceId) -> AppError {
    AppError::from_code(ErrorCode::DB_CORRUPT, trace.clone())
}

fn row_to_script(row: &SqliteRow) -> Result<Script, AppError> {
    let status_code: String = row.try_get("script_status").map_err(map_sqlx)?;
    let script_status =
        ScriptStatus::from_code(&status_code).ok_or_else(|| corrupt(&TraceId::generate()))?;
    Ok(Script {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        current_version_id: row.try_get("current_version_id").map_err(map_sqlx)?,
        script_status,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_version(row: &SqliteRow) -> Result<ScriptVersion, AppError> {
    let source_code: String = row.try_get("version_source").map_err(map_sqlx)?;
    let version_source = ScriptVersionSource::from_code(&source_code)
        .ok_or_else(|| corrupt(&TraceId::generate()))?;
    Ok(ScriptVersion {
        id: row.try_get("id").map_err(map_sqlx)?,
        script_id: row.try_get("script_id").map_err(map_sqlx)?,
        version_number: row.try_get("version_number").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        opening: row.try_get("opening").map_err(map_sqlx)?,
        body: row.try_get("body").map_err(map_sqlx)?,
        ending: row.try_get("ending").map_err(map_sqlx)?,
        call_to_action: row.try_get("call_to_action").map_err(map_sqlx)?,
        publish_caption: row.try_get("publish_caption").map_err(map_sqlx)?,
        plain_text: row.try_get("plain_text").map_err(map_sqlx)?,
        hashtags_json: row.try_get("hashtags_json").map_err(map_sqlx)?,
        version_source,
        change_summary: row.try_get("change_summary").map_err(map_sqlx)?,
        restored_from_version_id: row.try_get("restored_from_version_id").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
