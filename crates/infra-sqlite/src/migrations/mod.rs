//! SQLx 迁移框架：嵌入式迁移脚本、迁移记录 Repository 与不可变校验。

pub mod runner;

pub use runner::{
    is_allocated_version, MigrationRunner, MigrationSummary, DATABASE_ENGINE, W1_MAX_VERSION,
    W1_MIN_VERSION, W2_MAX_VERSION, W2_MIN_VERSION, W3_MAX_VERSION, W3_MIN_VERSION,
};
