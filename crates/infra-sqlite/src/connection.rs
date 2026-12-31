//! SQLite 连接初始化：WAL、外键、忙等待超时与 FTS5 可用性校验。
//!
//! 参数口径见 docs/04 §3.3（连接配置）、V1.2.14（SQLite 运行参数与并发策略）、
//! §3.8（第一阶段使用 SQLite FTS5）。

use std::path::Path;
use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
use sqlx::SqlitePool;

use crate::error::SqliteError;

/// 忙等待超时（毫秒）：docs/04 §3.3 默认值，V1.2.14 标注“压测后调整”，M0 先固定 5000。
pub const BUSY_TIMEOUT_MS: u64 = 5000;

/// 打开（不存在则创建）SQLite 数据库并完成启动参数初始化。
///
/// - journal_mode = WAL
/// - foreign_keys = ON
/// - busy_timeout = 5000ms
/// - 启动时校验 FTS5 编译可用
pub async fn connect<P: AsRef<Path>>(path: P) -> Result<SqlitePool, SqliteError> {
    let options = SqliteConnectOptions::new()
        .filename(path.as_ref())
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS));

    let pool = SqlitePool::connect_with(options).await?;
    ensure_fts5(&pool).await?;
    Ok(pool)
}

/// 校验当前 SQLite 编译选项中包含 `ENABLE_FTS5`（docs/04 §3.8）。
async fn ensure_fts5(pool: &SqlitePool) -> Result<(), SqliteError> {
    let (enabled,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM pragma_compile_options WHERE compile_options = 'ENABLE_FTS5'",
    )
    .fetch_one(pool)
    .await?;

    if enabled == 0 {
        return Err(SqliteError::Fts5Unavailable);
    }
    Ok(())
}
