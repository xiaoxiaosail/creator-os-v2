//! AI provider adapters for Creator OS: context construction, HTTP clients, usage
//! parsing, protocol adapters, retry and health checks.
//!
//! 本 crate 属于 infrastructure 层：实现 domain 定义的端口；`domain`、`shared`
//! 不依赖本 crate（docs/06 §5.1）。

pub mod acceptance_registry;
pub mod adapters;
pub mod context;
pub mod error;
pub mod health;
pub mod registry;
pub mod retry;

pub use acceptance_registry::AcceptanceCheckerRegistry;
pub use context::ContextBuilder;
pub use health::UnavailableProviderHealthPort;
pub use registry::build_adapter;
pub use retry::RetryPolicy;
