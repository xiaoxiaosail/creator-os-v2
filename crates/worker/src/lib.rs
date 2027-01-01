//! Worker crate：后台任务与 Outbox 派发运行时（W3-08）。
//!
//! 分层口径（docs/06 §5.4、§9.2）：本 crate 依赖 application / infra-sqlite /
//! domain / shared；任务处理器与事件处理器经注册表注入，运行时不复制业务规则。

pub mod runner;

pub use runner::{JobHandler, JobOutcome, OutboxHandler, Worker, WorkerConfig};
