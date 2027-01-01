//! MCP server protocol layer for Creator OS (STDIO transport, card W3-05).
//!
//! Boundary (docs/06 §3.2, §10.1; docs/07 §1.3): this crate is an interface
//! adapter. It carries JSON-RPC / MCP protocol handling, the runtime bridge
//! descriptor model and the tool registry seam. It must not open a database
//! connection, read or write business files, or depend on `infra-*`,
//! `application`, `domain`, `worker` or `tauri`. The 17 frozen tools,
//! permission / idempotency / audit wiring and the Streamable HTTP endpoint land
//! in W3-06.

pub mod bridge;
pub mod protocol;
pub mod registry;
pub mod session;

pub use bridge::{
    BridgeCode, BridgeDescriptor, BridgeError, LOOPBACK_HOST, SUPPORTED_PROTOCOL_VERSION,
};
pub use registry::{EmptyRegistry, ToolDescriptor, ToolRegistry};
pub use session::McpSession;
