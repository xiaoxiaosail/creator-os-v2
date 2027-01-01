//! 账号 / 平台仓储的 SQLite 适配器（实现 `domain::account` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 乐观锁由数据库保证，适配器把
//! 底层约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::account::{
    AccountListQuery, AccountStatus, CreatorAccount, CreatorAccountRepository, Platform,
    PlatformRepository, PlatformStatus,
};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

const ACCOUNT_COLUMNS: &str = "
    id, name, platform_id, account_identifier, account_type, homepage_url, positioning,
    content_direction, target_audience, content_style, operation_goal, business_goal,
    update_frequency, description, note, status, revision, created_at, updated_at, deleted_at
";

/// 平台字典 SQLite 仓储。
pub struct SqlitePlatformRepository {
    pool: SqlitePool,
}

impl SqlitePlatformRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl PlatformRepository for SqlitePlatformRepository {
    async fn list_active(&self) -> Result<Vec<Platform>, AppError> {
        let rows = sqlx::query(
            "SELECT id, platform_code, platform_name, platform_type, status, created_at, updated_at
             FROM platforms WHERE status = 'active' ORDER BY platform_code ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_platform).collect()
    }

    async fn find_active_by_id(&self, id: &str) -> Result<Option<Platform>, AppError> {
        let row = sqlx::query(
            "SELECT id, platform_code, platform_name, platform_type, status, created_at, updated_at
             FROM platforms WHERE id = ? AND status = 'active'",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx)?;

        row.map(|r| row_to_platform(&r)).transpose()
    }
}

/// 创作者账号 SQLite 仓储。
pub struct SqliteCreatorAccountRepository {
    pool: SqlitePool,
}

impl SqliteCreatorAccountRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl CreatorAccountRepository for SqliteCreatorAccountRepository {
    async fn create(&self, account: &CreatorAccount) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO creator_accounts
                (id, name, platform_id, account_identifier, account_type, homepage_url,
                 positioning, content_direction, target_audience, content_style, operation_goal,
                 business_goal, update_frequency, description, note, status, revision,
                 created_at, updated_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&account.id)
        .bind(&account.name)
        .bind(&account.platform_id)
        .bind(&account.account_identifier)
        .bind(&account.account_type)
        .bind(&account.homepage_url)
        .bind(&account.positioning)
        .bind(&account.content_direction)
        .bind(&account.target_audience)
        .bind(&account.content_style)
        .bind(&account.operation_goal)
        .bind(&account.business_goal)
        .bind(&account.update_frequency)
        .bind(&account.description)
        .bind(&account.note)
        .bind(account.status.as_str())
        .bind(account.revision)
        .bind(&account.created_at)
        .bind(&account.updated_at)
        .bind(&account.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn update(
        &self,
        account: &CreatorAccount,
        expected_revision: i64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE creator_accounts SET
                name = ?, account_type = ?, homepage_url = ?, positioning = ?,
                content_direction = ?, target_audience = ?, content_style = ?,
                operation_goal = ?, business_goal = ?, update_frequency = ?,
                description = ?, note = ?, revision = ?, updated_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(&account.name)
        .bind(&account.account_type)
        .bind(&account.homepage_url)
        .bind(&account.positioning)
        .bind(&account.content_direction)
        .bind(&account.target_audience)
        .bind(&account.content_style)
        .bind(&account.operation_goal)
        .bind(&account.business_goal)
        .bind(&account.update_frequency)
        .bind(&account.description)
        .bind(&account.note)
        .bind(account.revision)
        .bind(&account.updated_at)
        .bind(&account.id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn archive(
        &self,
        id: &str,
        expected_revision: i64,
        archived_at: &str,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE creator_accounts
             SET status = 'archived', revision = revision + 1, updated_at = ?, deleted_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(archived_at)
        .bind(archived_at)
        .bind(id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<CreatorAccount>, AppError> {
        let sql = format!("SELECT {ACCOUNT_COLUMNS} FROM creator_accounts WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_account(&r)).transpose()
    }

    async fn list(
        &self,
        query: &AccountListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<CreatorAccount>, AppError> {
        let mut where_clauses: Vec<&str> = Vec::new();
        if query.platform_id.is_some() {
            where_clauses.push("platform_id = ?");
        }
        if query.status.is_some() {
            where_clauses.push("status = ?");
        }
        let where_sql = if where_clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", where_clauses.join(" AND "))
        };

        let count_sql = format!("SELECT COUNT(*) FROM creator_accounts {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(platform_id) = &query.platform_id {
            count_q = count_q.bind(platform_id);
        }
        if let Some(status) = &query.status {
            count_q = count_q.bind(status.as_str());
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {ACCOUNT_COLUMNS} FROM creator_accounts {where_sql}
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(platform_id) = &query.platform_id {
            list_q = list_q.bind(platform_id);
        }
        if let Some(status) = &query.status {
            list_q = list_q.bind(status.as_str());
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<CreatorAccount> =
            rows.iter().map(row_to_account).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }
}

fn row_to_platform(row: &SqliteRow) -> Result<Platform, AppError> {
    let status_text: String = row.try_get("status").map_err(map_sqlx)?;
    let status = PlatformStatus::from_code(&status_text)
        .ok_or_else(|| AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate()))?;
    Ok(Platform {
        id: row.try_get("id").map_err(map_sqlx)?,
        platform_code: row.try_get("platform_code").map_err(map_sqlx)?,
        platform_name: row.try_get("platform_name").map_err(map_sqlx)?,
        platform_type: row.try_get("platform_type").map_err(map_sqlx)?,
        status,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_account(row: &SqliteRow) -> Result<CreatorAccount, AppError> {
    let status_text: String = row.try_get("status").map_err(map_sqlx)?;
    let status = AccountStatus::from_code(&status_text)
        .ok_or_else(|| AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate()))?;
    Ok(CreatorAccount {
        id: row.try_get("id").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        platform_id: row.try_get("platform_id").map_err(map_sqlx)?,
        account_identifier: row.try_get("account_identifier").map_err(map_sqlx)?,
        account_type: row.try_get("account_type").map_err(map_sqlx)?,
        homepage_url: row.try_get("homepage_url").map_err(map_sqlx)?,
        positioning: row.try_get("positioning").map_err(map_sqlx)?,
        content_direction: row.try_get("content_direction").map_err(map_sqlx)?,
        target_audience: row.try_get("target_audience").map_err(map_sqlx)?,
        content_style: row.try_get("content_style").map_err(map_sqlx)?,
        operation_goal: row.try_get("operation_goal").map_err(map_sqlx)?,
        business_goal: row.try_get("business_goal").map_err(map_sqlx)?,
        update_frequency: row.try_get("update_frequency").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        note: row.try_get("note").map_err(map_sqlx)?,
        status,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
        deleted_at: row.try_get("deleted_at").map_err(map_sqlx)?,
    })
}

/// 把 SQLx 约束 / 访问错误映射为冻结错误码；不把底层消息透出到对外信封。
pub(crate) fn map_sqlx(err: sqlx::Error) -> AppError {
    let lower = err
        .as_database_error()
        .map(|db| db.message().to_lowercase())
        .unwrap_or_default();

    let code = if lower.contains("unique") {
        ErrorCode::CONFLICT
    } else if lower.contains("foreign key") {
        ErrorCode::PRECONDITION_FAILED
    } else if lower.contains("busy") || lower.contains("locked") {
        ErrorCode::DB_BUSY
    } else {
        ErrorCode::DB_CORRUPT
    };

    AppError::from_code(code, TraceId::generate())
}
