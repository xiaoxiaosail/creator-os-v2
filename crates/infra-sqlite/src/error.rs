//! 数据库连接与迁移过程中产生的错误。
//!
//! 本类型是 infra 层本地错误；在适配器边界统一映射为共享 [`AppError`] 信封
//! （docs/06 §13.1 AdapterError），对外不携带 SQL、路径或敏感片段（W10-N-04）。

use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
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

    /// 迁移编号超出已分配号段（W1 0001–0099、W3 0200–0299，docs/22 附录 D）。
    #[error("migration version {version} is outside allocated segments 0001–0099 / 0200–0299")]
    MigrationOutOfRange { version: i64 },

    /// 当前 SQLite 构建未启用 FTS5（docs/04 §3.8、§15.1）。
    #[error("FTS5 is not available in the bundled SQLite build")]
    Fts5Unavailable,

    /// 数据库文件/目录创建或权限收紧失败（SEC-03）。
    #[error("database file system setup failed")]
    FsSetup(#[from] std::io::Error),
}

impl From<SqliteError> for AppError {
    fn from(err: SqliteError) -> Self {
        let trace_id = TraceId::generate();
        match err {
            SqliteError::Access(sqlx_err) => {
                // 锁等待 / 忙等待归类为可重试的 DB_BUSY；其余访问失败按损坏处理。
                // 这里只做保守的字符串归类，不把底层 SQL/错误文本带到对外信封。
                let lower = sqlx_err.to_string().to_lowercase();
                let code = if lower.contains("busy") || lower.contains("locked") {
                    ErrorCode::DB_BUSY
                } else {
                    ErrorCode::DB_CORRUPT
                };
                AppError::from_code(code, trace_id)
            }
            SqliteError::ChecksumMismatch { .. } => {
                AppError::from_code(ErrorCode::DB_CORRUPT, trace_id)
            }
            SqliteError::MigrationFailed { .. } => {
                AppError::from_code(ErrorCode::MIGRATION_FAILED, trace_id)
            }
            SqliteError::MigrationOutOfRange { .. } => {
                AppError::from_code(ErrorCode::INVALID_STATE, trace_id)
            }
            SqliteError::Fts5Unavailable => AppError::from_code(ErrorCode::DB_CORRUPT, trace_id),
            SqliteError::FsSetup(_) => AppError::from_code(ErrorCode::DB_CORRUPT, trace_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_migration_failure_to_frozen_code() {
        let err = SqliteError::MigrationFailed {
            version: 1,
            name: "0001_bootstrap".to_string(),
            message: "column mismatch".to_string(),
        };
        let app_err: AppError = err.into();
        assert_eq!(app_err.code, "MIGRATION_FAILED");
        assert!(!app_err.trace_id.is_empty());
        assert!(!app_err.message.is_empty());
    }

    #[test]
    fn maps_checksum_mismatch_to_corrupt() {
        let err = SqliteError::ChecksumMismatch {
            version: 1,
            recorded: "aaa".to_string(),
            current: "bbb".to_string(),
        };
        let app_err: AppError = err.into();
        assert_eq!(app_err.code, "DB_CORRUPT");
    }

    #[test]
    fn envelope_does_not_carry_raw_sql_or_path() {
        let err = SqliteError::MigrationFailed {
            version: 2,
            name: "0002_logs_and_audit".to_string(),
            message: "no such table: /var/lib/creator/secret.db".to_string(),
        };
        let app_err: AppError = err.into();
        assert!(!app_err.message.contains("/var/lib"));
        assert!(!app_err.message.contains("secret.db"));
    }
}
