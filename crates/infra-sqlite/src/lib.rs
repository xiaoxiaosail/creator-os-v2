//! SQLite 基础设施适配器：SQLx 连接初始化、迁移框架与系统基础表仓储边界。
//!
//! 分层口径（docs/06 §2、W0 裁决 W0-2026-12-31-02 N-05）：本 crate 属于
//! infrastructure 层，实现 domain/application 定义的端口；`domain`、`shared`
//! 不依赖本 crate。
//!
//! M0 W1-02：SQLx 迁移框架、0001–0099 号段系统基础表、迁移 checksum 与
//! 不可变校验；业务域仓储由后续卡片在本 crate 内补充。

pub mod account;
pub mod audit;
pub mod connection;
pub mod error;
pub mod migrations;

pub use error::SqliteError;
