//! JSON-RPC 2.0 framing and MCP message DTOs (docs/07 §2.2, §3.2, §3.4).
//!
//! This module carries only wire shapes; method routing and session state live in
//! [`crate::session`]. No business rule, database or file-system access belongs here.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// JSON-RPC protocol version spoken on the wire (JSON-RPC 2.0, not the MCP protocol version).
pub const JSONRPC_VERSION: &str = "2.0";

/// MCP response/success envelope schema version (docs/07 §3.4).
pub const SCHEMA_VERSION: &str = "1.1";

// ---- Standard JSON-RPC 2.0 error codes (JSON-RPC spec §5.1) ----

/// Invalid JSON was received by the server.
pub const CODE_PARSE_ERROR: i32 = -32700;
/// The JSON sent is not a valid Request object.
pub const CODE_INVALID_REQUEST: i32 = -32600;
/// The method does not exist / is not available.
pub const CODE_METHOD_NOT_FOUND: i32 = -32601;
/// Invalid method parameter(s).
pub const CODE_INVALID_PARAMS: i32 = -32602;
/// Internal JSON-RPC error.
pub const CODE_INTERNAL_ERROR: i32 = -32603;

/// A parsed JSON-RPC 2.0 request. `id` is omitted for notifications.
#[derive(Debug, Clone, Deserialize)]
pub struct RpcRequest {
    #[serde(default)]
    pub jsonrpc: Option<String>,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

/// A JSON-RPC 2.0 response body. Exactly one of `result` / `error` is set.
#[derive(Debug, Clone, Serialize)]
pub struct RpcResponse {
    pub jsonrpc: &'static str,
    pub id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

/// JSON-RPC error object.
#[derive(Debug, Clone, Serialize)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcResponse {
    /// Builds a success response for the given request id.
    pub fn success(id: Option<Value>, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: Some(result),
            error: None,
        }
    }

    /// Builds an error response for the given request id.
    pub fn failure(
        id: Option<Value>,
        code: i32,
        message: impl Into<String>,
        data: Option<Value>,
    ) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: None,
            error: Some(RpcError {
                code,
                message: message.into(),
                data,
            }),
        }
    }
}

// ---- MCP `initialize` params / result (docs/07 §2.2, §2.5) ----

/// `initialize` request parameters.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct InitializeParams {
    #[serde(rename = "protocolVersion", default)]
    pub protocol_version: Option<String>,
    #[serde(default)]
    pub capabilities: Option<Value>,
    #[serde(rename = "clientInfo", default)]
    pub client_info: Option<Value>,
}

/// Server identity advertised during the handshake.
#[derive(Debug, Clone, Serialize)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
}

/// Capabilities advertised by this server. Only tools are declared in this card;
/// resources / prompts arrive with later cards (docs/07 §2.5: do not claim
/// capabilities we do not support).
#[derive(Debug, Clone, Serialize, Default)]
pub struct ServerCapabilities {
    pub tools: ToolsCapability,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ToolsCapability {
    #[serde(rename = "listChanged", skip_serializing_if = "Option::is_none")]
    pub list_changed: Option<bool>,
}

/// `initialize` result.
#[derive(Debug, Clone, Serialize)]
pub struct InitializeResult {
    #[serde(rename = "protocolVersion")]
    pub protocol_version: String,
    pub capabilities: ServerCapabilities,
    #[serde(rename = "serverInfo")]
    pub server_info: ServerInfo,
}

// ---- MCP tools/call params (docs/07 §5) ----

/// `tools/call` request parameters.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CallToolParams {
    pub name: String,
    #[serde(default)]
    pub arguments: Option<Value>,
}

/// One MCP content item returned by a tool call.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum ContentItem {
    #[serde(rename = "text")]
    Text { text: String },
}

/// `tools/call` result.
#[derive(Debug, Clone, Serialize)]
pub struct CallToolResult {
    pub content: Vec<ContentItem>,
    #[serde(rename = "isError")]
    pub is_error: bool,
    #[serde(rename = "structuredContent", skip_serializing_if = "Option::is_none")]
    pub structured_content: Option<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_response_serializes_result_only() {
        let resp = RpcResponse::success(
            Some(Value::from(1)),
            Value::String("ok".to_string()),
        );
        let value = serde_json::to_value(&resp).expect("serialize");
        assert_eq!(value["jsonrpc"], JSONRPC_VERSION);
        assert_eq!(value["id"], Value::from(1));
        assert!(value.get("error").is_none());
        assert_eq!(value["result"], Value::String("ok".to_string()));
    }

    #[test]
    fn failure_response_serializes_error_only() {
        let resp = RpcResponse::failure(
            Some(Value::from(2)),
            CODE_METHOD_NOT_FOUND,
            "method not found",
            None,
        );
        let value = serde_json::to_value(&resp).expect("serialize");
        assert!(value.get("result").is_none());
        assert_eq!(value["error"]["code"], Value::from(CODE_METHOD_NOT_FOUND));
        assert_eq!(value["error"]["message"], Value::from("method not found"));
    }

    #[test]
    fn request_parses_notification_without_id() {
        let raw = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        let req: RpcRequest = serde_json::from_str(raw).expect("parse");
        assert!(req.id.is_none());
        assert_eq!(req.method, "notifications/initialized");
        assert!(req.params.is_none());
    }

    #[test]
    fn initialize_params_renames_snake_case_fields() {
        let raw = r#"{"protocolVersion":"2025-03-26","clientInfo":{"name":"doubao"}}"#;
        let params: InitializeParams = serde_json::from_str(raw).expect("parse");
        assert_eq!(
            params.protocol_version.as_deref(),
            Some("2025-03-26")
        );
        assert!(params.client_info.is_some());
    }
}
