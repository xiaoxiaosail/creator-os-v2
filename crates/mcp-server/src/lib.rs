//! MCP server protocol layer for Creator OS (STDIO + Streamable HTTP, card W3-06).
//!
//! Boundary (docs/06 §3.2, §10.1; docs/07 §1.3): this crate is an interface
//! adapter. It carries JSON-RPC / MCP protocol handling, the runtime bridge
//! descriptor model, the 17 frozen tool catalog, the policy gate and the
//! Streamable HTTP transport. It must not open a database connection, read or
//! write business files, or depend on `infra-*`, `application`, `domain`,
//! `worker` or `tauri`. Business execution, approval persistence and audit
//! writes are reached through the injected sink/executor ports.

pub mod bridge;
pub mod config;
pub mod http;
pub mod policy;
pub mod protocol;
pub mod registry;
pub mod session;
pub mod tools;

pub use bridge::{
    BridgeCode, BridgeDescriptor, BridgeError, LOOPBACK_HOST, SUPPORTED_PROTOCOL_VERSION,
};
pub use config::McpHttpConfig;
pub use http::{serve, HttpRequest, HttpResponse, McpHttpEndpoint};
pub use policy::{
    ApprovalSink, AuditRecord, AuditSink, CallContext, IdempotencyRecord, IdempotencySink,
    MemoryIdempotency, PolicyRegistry, RateLimiter, ToolExecutor, ToolStatusSink,
};
pub use registry::{EmptyRegistry, ToolDescriptor, ToolRegistry};
pub use session::McpSession;
pub use tools::{FrozenCatalog, FrozenToolDef, Permission};
