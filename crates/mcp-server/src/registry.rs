//! Tool registry seam (docs/07 §3.8, §4).
//!
//! This card defines the protocol-facing registry interface only. The 17 frozen
//! tools and their permission / idempotency / audit wiring land in W3-06; the
//! [`EmptyRegistry`] is the P0 placeholder returned by `tools/list` and used for
//! `tools/call` until that registry is mounted.

use serde::Serialize;
use serde_json::Value;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::policy::CallContext;
use crate::protocol::CallToolResult;

/// One tool advertised by `tools/list` (docs/07 §3.8).
#[derive(Debug, Clone, Serialize)]
pub struct ToolDescriptor {
    /// Lower-snake_case `domain_verb`, globally unique (docs/07 §3.1).
    pub name: String,
    /// Human/model-facing description; states boundary, preconditions, output
    /// format and failure handling; contains no hidden instructions (docs/07 §3.8).
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
    #[serde(rename = "outputSchema", skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<Value>,
    /// Semantic version of the tool definition.
    pub version: String,
    /// Permission level: `read` / `write` / `high_risk` (docs/07 §3.6).
    pub permission: String,
}

/// Tool dispatch interface implemented by the concrete registry.
pub trait ToolRegistry {
    /// Lists currently advertised tool descriptors.
    fn list(&self) -> Vec<ToolDescriptor>;

    /// Executes one tool call. Business validation, permission checks and audit
    /// happen behind the application service in the concrete implementation.
    fn call(&self, name: &str, arguments: Option<&Value>) -> Result<CallToolResult, AppError>;

    /// Executes one call with the caller context attached (HTTP transport).
    /// The default implementation drops the context; context-aware registries
    /// override it.
    fn call_with_context(
        &self,
        name: &str,
        arguments: Option<&Value>,
        _ctx: &CallContext,
    ) -> Result<CallToolResult, AppError> {
        self.call(name, arguments)
    }
}

/// Placeholder registry: advertises no tools and rejects every call.
pub struct EmptyRegistry;

impl ToolRegistry for EmptyRegistry {
    fn list(&self) -> Vec<ToolDescriptor> {
        Vec::new()
    }

    fn call(&self, _name: &str, _arguments: Option<&Value>) -> Result<CallToolResult, AppError> {
        Err(AppError::from_code(
            ErrorCode::NOT_FOUND,
            TraceId::generate(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_registry_advertises_nothing() {
        let registry = EmptyRegistry;
        assert!(registry.list().is_empty());
    }

    #[test]
    fn empty_registry_rejects_call_with_not_found() {
        let registry = EmptyRegistry;
        let err = registry
            .call("project_query", None)
            .expect_err("empty registry rejects");
        assert_eq!(err.code, "NOT_FOUND");
    }
}
