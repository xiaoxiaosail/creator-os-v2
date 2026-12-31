//! 数据库连接与迁移过程中产生的错误。
//!
//! M0 阶段 W1-03 将引入统一 `AppError`；本卡先在 infra 层定义本地错误类型，
//! 后续由 application/命令层映射到统一错误信封。

use thiserror::Error;

/// SQLite 基础设施适配器错误。
#[derive(Debug, Error)]
pub enum SqliteError {
    /// 连接数据库或执行 SQL 失败。
    #[error("database access failed: {0}")]
    Access(#[from] sqlx::Error),

    /// 已执行迁移的文件校验值与当前文件不一致（迁移不可变约束被破坏）。
    #[error("migration {version} checksum mismatch: recorded '{recorded}', current '{current}'")]
    ChecksumMismatch {
        version: i64,
        recorded: String,
        current: String,
    },

    /// 迁移脚本执行失败。
    #[error("migration {version} '{name}' failed: {message}")]
    MigrationFailed {
        version: i64,
        name: String,
        message: String,
    },

    /// 迁移编号超出 W1 号段 0001–0099（docs/22 附录 D）。
    #[error("migration version {version} is outside W1 range 0001–0099")]
    MigrationOutOfRange { version: i64 },

    /// 当前 SQLite 构建未启用 FTS5（docs/04 §3.8、§15.1）。
    #[error("FTS5 is not available in the bundled SQLite build")]
    Fts5Unavailable,
}
