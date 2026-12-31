//! SQLite 连接初始化：WAL、外键、忙等待超时与 FTS5 可用性校验。
//!
//! 参数口径见 docs/04 §3.3（连接配置）、V1.2.14（SQLite 运行参数与并发策略）、
//! §3.8（第一阶段使用 SQLite FTS5）。

use std::path::Path;
use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
use sqlx::{SqlitePool, SqlitePoolOptions};

use crate::error::SqliteError;

/// 连接初始参数。
///
/// 注意（M0-N-12 / 04 V1.2.14、06 §6.2）：`busy_timeout`、连接池上限等并发参数
/// 仅为 M0 可配置初始值，必须在真实 Windows 工作站压测后定值；本基座卡不写死未测数字。
#[derive(Debug, Clone)]
pub struct ConnectConfig {
    /// 忙等待超时（毫秒）。04 §3.3 默认初始值 5000ms，待真实工作站压测后调整。
    pub busy_timeout_ms: u64,
    /// 连接池最大连接数。SQLite 单写者，M0 初始值 1，待真实工作站压测后调整。
    pub max_connections: u32,
}

impl Default for ConnectConfig {
    fn default() -> Self {
        Self {
            busy_timeout_ms: 5000,
            max_connections: 1,
        }
    }
}

/// 打开（不存在则创建）SQLite 数据库并完成启动参数初始化（使用默认配置）。
///
/// - journal_mode = WAL
/// - foreign_keys = ON
/// - busy_timeout = [`ConnectConfig::default().busy_timeout_ms`]
/// - 启动时校验 FTS5 编译可用
pub async fn connect<P: AsRef<Path>>(path: P) -> Result<SqlitePool, SqliteError> {
    connect_with_config(path, ConnectConfig::default()).await
}

/// 以自定义配置打开 SQLite 数据库，完成启动参数初始化与 FTS5 校验。
pub async fn connect_with_config<P: AsRef<Path>>(
    path: P,
    config: ConnectConfig,
) -> Result<SqlitePool, SqliteError> {
    let options = SqliteConnectOptions::new()
        .filename(path.as_ref())
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_millis(config.busy_timeout_ms));

    let pool = SqlitePoolOptions::new()
        .max_connections(config.max_connections)
        .connect_with(options)
        .await?;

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
