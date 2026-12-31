//! SQLx 迁移框架：嵌入式迁移脚本、迁移记录 Repository 与不可变校验。

pub mod runner;

pub use runner::{MigrationRunner, MigrationSummary, DATABASE_ENGINE, MAX_VERSION, MIN_VERSION};
