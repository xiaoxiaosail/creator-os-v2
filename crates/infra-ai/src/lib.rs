//! AI provider adapters for Creator OS: context construction, HTTP clients, usage
//! parsing and health checks.
//!
//! 本 crate 属于 infrastructure 层：实现 domain 定义的端口；`domain`、`shared`
//! 不依赖本 crate（docs/06 §5.1）。

pub mod acceptance_registry;
pub mod context;
pub mod health;

pub use acceptance_registry::AcceptanceCheckerRegistry;
pub use context::ContextBuilder;
pub use health::UnavailableProviderHealthPort;
