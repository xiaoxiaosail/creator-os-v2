//! 迁移运行器与迁移记录 Repository。
//!
//! 职责（docs/04 V1.2.8、V1.2.17、§10.2）：
//! - 按编号递增顺序执行嵌入式迁移脚本；
//! - 在 `database_migrations` 记录迁移编号、名称、文件校验值、执行耗时、状态、
//!   应用版本与数据库引擎；
//! - 已成功执行的迁移脚本不可修改：重复执行时校验 checksum，不一致即拒绝；
//! - 同一库重复升级是幂等的：已成功且 checksum 匹配的迁移直接跳过。

use std::time::Instant;

use sqlx::SqlitePool;
use tracing::debug;
use uuid::Uuid;

use crate::error::SqliteError;

/// 写入 `database_migrations.database_engine` 的引擎标识。
pub const DATABASE_ENGINE: &str = "sqlite";

/// W1 迁移号段（docs/22 附录 D：W1 0001–0099）。
pub const W1_MIN_VERSION: i64 = 1;
pub const W1_MAX_VERSION: i64 = 99;

/// W2 迁移号段（docs/22 附录 D：W2 0100–0199）。
pub const W2_MIN_VERSION: i64 = 100;
pub const W2_MAX_VERSION: i64 = 199;

/// W3 迁移号段（docs/22 附录 D：W3 0200–0299）。
pub const W3_MIN_VERSION: i64 = 200;
pub const W3_MAX_VERSION: i64 = 299;

/// W6 迁移号段（docs/22 附录 D：W6 0300–0399）。
pub const W6_MIN_VERSION: i64 = 300;
pub const W6_MAX_VERSION: i64 = 399;

/// 判断迁移编号是否落在已分配号段内（W1 0001–0099、W2 0100–0199、W3 0200–0299、W6 0300–0399）。
pub fn is_allocated_version(version: i64) -> bool {
    (W1_MIN_VERSION..=W1_MAX_VERSION).contains(&version)
        || (W2_MIN_VERSION..=W2_MAX_VERSION).contains(&version)
        || (W3_MIN_VERSION..=W3_MAX_VERSION).contains(&version)
        || (W6_MIN_VERSION..=W6_MAX_VERSION).contains(&version)
}

/// 一条已执行迁移的摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationSummary {
    /// 迁移编号（4 位号段内的整数）。
    pub version: i64,
    /// 迁移名称（文件名中编号之后的描述部分）。
    pub name: String,
    /// 迁移文件校验值（hex 编码，算法沿用 SQLx 嵌入式迁移 checksum）。
    pub checksum: String,
    /// 本次执行耗时（毫秒）。
    pub duration_ms: i64,
    /// 执行状态：`success` / `failed`。
    pub status: String,
}

/// 迁移运行器。应用版本在构造时固定，随每条迁移记录入库。
pub struct MigrationRunner {
    app_version: String,
}

impl MigrationRunner {
    /// 以给定应用版本构造运行器；数据库引擎固定为 [`DATABASE_ENGINE`]。
    pub fn new(app_version: impl Into<String>) -> Self {
        Self {
            app_version: app_version.into(),
        }
    }

    /// 对给定连接池执行全部尚未成功应用的迁移；重复调用幂等。
    ///
    /// - 空库：依次执行全部迁移并写入 `database_migrations`。
    /// - 已升级：逐条校验 checksum，匹配则跳过；不匹配返回
    ///   [`SqliteError::ChecksumMismatch`]，拒绝继续。
    pub async fn run(&self, pool: &SqlitePool) -> Result<Vec<MigrationSummary>, SqliteError> {
        let migrator = sqlx::migrate!("./migrations");

        for migration in migrator.iter() {
            if !is_allocated_version(migration.version) {
                return Err(SqliteError::MigrationOutOfRange {
                    version: migration.version,
                });
            }
        }

        let tracking_exists = tracking_table_exists(pool).await?;
        let mut summaries = Vec::with_capacity(migrator.iter().count());

        for migration in migrator.iter() {
            let checksum = to_hex(migration.checksum.as_ref());
            let name = migration.description.as_ref().to_owned();

            let existing = if tracking_exists {
                find_applied(pool, migration.version).await?
            } else {
                None
            };

            if let Some(record) = existing {
                if record.checksum != checksum {
                    return Err(SqliteError::ChecksumMismatch {
                        version: migration.version,
                        recorded: record.checksum,
                        current: checksum,
                    });
                }
                if record.status == "success" {
                    debug!(
                        version = migration.version,
                        name = name,
                        "migration already applied, skipping"
                    );
                    summaries.push(MigrationSummary {
                        version: migration.version,
                        name,
                        checksum,
                        duration_ms: 0,
                        status: record.status,
                    });
                    continue;
                }
                // 历史记录为 failed：重新执行，成功后 upsert 覆盖旧记录。
                debug!(
                    version = migration.version,
                    name = name,
                    "previous migration attempt failed, re-running"
                );
            }

            let started = Instant::now();
            match self.apply_one(pool, migration, &name, &checksum).await {
                Ok(duration_ms) => {
                    summaries.push(MigrationSummary {
                        version: migration.version,
                        name,
                        checksum,
                        duration_ms,
                        status: "success".to_owned(),
                    });
                }
                Err(error) => {
                    let duration_ms = started.elapsed().as_millis() as i64;
                    let message = error.to_string();
                    record_failed(
                        pool,
                        migration.version,
                        &name,
                        &checksum,
                        duration_ms,
                        &message,
                        &self.app_version,
                    )
                    .await?;
                    return Err(SqliteError::MigrationFailed {
                        version: migration.version,
                        name,
                        message,
                    });
                }
            }
        }

        Ok(summaries)
    }

    /// 在单个事务内执行迁移脚本并写入成功记录，返回本次执行耗时（毫秒）。
    async fn apply_one(
        &self,
        pool: &SqlitePool,
        migration: &sqlx::migrate::Migration,
        name: &str,
        checksum: &str,
    ) -> Result<i64, SqliteError> {
        let started = Instant::now();
        let mut tx = pool.begin().await?;

        sqlx::raw_sql(migration.sql.clone())
            .execute(&mut *tx)
            .await?;

        let duration_ms = started.elapsed().as_millis() as i64;
        sqlx::query(
            r#"
            INSERT INTO database_migrations
                (id, migration_version, migration_name, checksum, applied_at,
                 execution_status, execution_duration_ms, error_code, error_message,
                 app_version, database_engine)
            VALUES (?, ?, ?, ?, CURRENT_TIMESTAMP, 'success', ?, NULL, NULL, ?, ?)
            ON CONFLICT(migration_version) DO UPDATE SET
                checksum = excluded.checksum,
                migration_name = excluded.migration_name,
                applied_at = CURRENT_TIMESTAMP,
                execution_status = 'success',
                execution_duration_ms = excluded.execution_duration_ms,
                error_code = NULL,
                error_message = NULL,
                app_version = excluded.app_version,
                database_engine = excluded.database_engine
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(migration.version)
        .bind(name)
        .bind(checksum)
        .bind(duration_ms)
        .bind(&self.app_version)
        .bind(DATABASE_ENGINE)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(duration_ms)
    }
}

/// `database_migrations` 中已存在的一条记录。
struct AppliedRecord {
    checksum: String,
    status: String,
}

/// 判断迁移记录表是否已存在（首个迁移脚本负责创建它）。
async fn tracking_table_exists(pool: &SqlitePool) -> Result<bool, SqliteError> {
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'database_migrations'",
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.is_some())
}

/// 按迁移编号读取已有记录。
async fn find_applied(
    pool: &SqlitePool,
    version: i64,
) -> Result<Option<AppliedRecord>, SqliteError> {
    let row = sqlx::query_as::<_, (String, String)>(
        "SELECT checksum, execution_status FROM database_migrations WHERE migration_version = ?",
    )
    .bind(version)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(checksum, status)| AppliedRecord { checksum, status }))
}

/// 迁移失败后单独写入一条 failed 记录（不回滚已失败脚本的事务）。
#[allow(clippy::too_many_arguments)]
async fn record_failed(
    pool: &SqlitePool,
    version: i64,
    name: &str,
    checksum: &str,
    duration_ms: i64,
    error_message: &str,
    app_version: &str,
) -> Result<(), SqliteError> {
    if !tracking_table_exists(pool).await? {
        return Ok(());
    }

    sqlx::query(
        r#"
        INSERT INTO database_migrations
            (id, migration_version, migration_name, checksum, applied_at,
             execution_status, execution_duration_ms, error_code, error_message,
             app_version, database_engine)
        VALUES (?, ?, ?, ?, CURRENT_TIMESTAMP, 'failed', ?, 'MIGRATION_FAILED', ?, ?, ?)
        ON CONFLICT(migration_version) DO UPDATE SET
            checksum = excluded.checksum,
            applied_at = CURRENT_TIMESTAMP,
            execution_status = 'failed',
            execution_duration_ms = excluded.execution_duration_ms,
            error_code = excluded.error_code,
            error_message = excluded.error_message,
            app_version = excluded.app_version,
            database_engine = excluded.database_engine
        "#,
    )
    .bind(Uuid::new_v4().to_string())
    .bind(version)
    .bind(name)
    .bind(checksum)
    .bind(duration_ms)
    .bind(error_message)
    .bind(app_version)
    .bind(DATABASE_ENGINE)
    .execute(pool)
    .await?;

    Ok(())
}

/// 把字节串编码为小写 hex（避免引入额外哈希依赖；与文件校验值的存储口径一致）。
fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}
