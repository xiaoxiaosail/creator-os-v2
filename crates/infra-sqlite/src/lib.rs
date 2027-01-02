//! SQLite 基础设施适配器：SQLx 连接初始化、迁移框架与系统基础表仓储边界。
//!
//! 分层口径（docs/06 §2、W0 裁决 W0-2026-12-31-02 N-05）：本 crate 属于
//! infrastructure 层，实现 domain/application 定义的端口；`domain`、`shared`
//! 不依赖本 crate。
//!
//! W1-02：SQLx 迁移框架、0001–0099 号段系统基础表、迁移 checksum 与不可变校验。
//! W3-01：0200–0299 号段 AI/MCP/Skills/工作流域表与核心聚合仓储适配器。
//! W3-08：后台任务 / Outbox / 幂等键 / 工作流定义仓储适配器与补充索引。

pub mod account;
pub mod asset;
pub mod audit;
pub mod backup_ops;
pub mod connection;
pub mod error;
pub mod experiments;
pub mod import_job;
pub mod migrations;
pub mod ops;
pub mod permissions;
pub mod prediction;
pub mod production;
pub mod project;
pub mod repository;
pub mod research;
pub mod scoring;
pub mod script;
pub mod storyboard;
pub mod topic;

pub use backup_ops::{BackupPaths, SqliteBackupOperations};
pub use error::SqliteError;
pub use import_job::SqliteImportJobRepository;
