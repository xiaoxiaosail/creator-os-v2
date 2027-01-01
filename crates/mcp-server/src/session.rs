//! MCP session state machine and JSON-RPC method routing (docs/07 §2.3, §3.4, §8.1).
//!
//! The session is pure logic: it operates on raw frame strings and returns the
//! serialized response line (if any). STDIN/STDOUT streaming lives in the
//! sidecar binary. Tool dispatch goes through the injected [`ToolRegistry`];
//! this card mounts the [`EmptyRegistry`] placeholder.

use serde_json::Value;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::bridge::{BridgeError, SUPPORTED_PROTOCOL_VERSION};
use crate::policy::CallContext;
use crate::protocol::{
    CallToolParams, CallToolResult, ContentItem, InitializeParams, InitializeResult, RpcRequest,
    RpcResponse, ServerCapabilities, ServerInfo, ToolsCapability, CODE_INTERNAL_ERROR,
    CODE_INVALID_PARAMS, CODE_INVALID_REQUEST, CODE_METHOD_NOT_FOUND, CODE_PARSE_ERROR,
    JSONRPC_VERSION, SCHEMA_VERSION,
};
use crate::registry::{EmptyRegistry, ToolRegistry};

/// Method name: client signals the `initialize` handshake is done.
const METHOD_INITIALIZED_NOTIFICATION: &str = "notifications/initialized";
const METHOD_INITIALIZE: &str = "initialize";
const METHOD_TOOLS_LIST: &str = "tools/list";
const METHOD_TOOLS_CALL: &str = "tools/call";

/// One MCP session over a single STDIO or HTTP connection.
pub struct McpSession<R: ToolRegistry> {
    registry: R,
    initialized: bool,
    context: CallContext,
}

impl Default for McpSession<EmptyRegistry> {
    fn default() -> Self {
        Self::new(EmptyRegistry)
    }
}

impl<R: ToolRegistry> McpSession<R> {
    /// Creates a session backed by the given tool registry.
    pub fn new(registry: R) -> Self {
        Self::with_context(registry, CallContext::default())
    }

    /// Creates a session carrying the caller context supplied by the transport.
    pub fn with_context(registry: R, context: CallContext) -> Self {
        Self {
            registry,
            initialized: false,
            context,
        }
    }

    /// Handles one raw JSON-RPC frame.
    ///
    /// Returns `Ok(None)` for notifications (no response on the wire),
    /// `Ok(Some(line))` for a serialized response, and `Err(BridgeError)` for a
    /// fatal bridge-level failure that terminates the session.
    pub fn handle_frame(&mut self, raw: &str) -> Result<Option<String>, BridgeError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let request: RpcRequest = match serde_json::from_str(trimmed) {
            Ok(request) => request,
            Err(error) => {
                let response = RpcResponse::failure(
                    None,
                    CODE_PARSE_ERROR,
                    "请求不是合法 JSON",
                    Some(Value::String(error.to_string())),
                );
                return Ok(Some(serialize_response(&response)));
            }
        };

        if request.jsonrpc.as_deref() != Some(JSONRPC_VERSION) {
            let response = RpcResponse::failure(
                request.id.clone(),
                CODE_INVALID_REQUEST,
                "jsonrpc 字段必须为 2.0",
                None,
            );
            return Ok(Some(serialize_response(&response)));
        }

        match request.method.as_str() {
            METHOD_INITIALIZED_NOTIFICATION => Ok(None),
            METHOD_INITIALIZE => self.handle_initialize(request.id, request.params),
            METHOD_TOOLS_LIST => self.handle_tools_list(request.id),
            METHOD_TOOLS_CALL => self.handle_tools_call(request.id, request.params),
            _ => {
                let response = RpcResponse::failure(
                    request.id.clone(),
                    CODE_METHOD_NOT_FOUND,
                    format!("未知方法: {}", request.method),
                    None,
                );
                Ok(Some(serialize_response(&response)))
            }
        }
    }

    fn handle_initialize(
        &mut self,
        id: Option<Value>,
        params: Option<Value>,
    ) -> Result<Option<String>, BridgeError> {
        let params: InitializeParams = match params {
            Some(value) => match serde_json::from_value::<InitializeParams>(value) {
                Ok(params) => params,
                // Bad parameter shape is a frame-local validation failure: the
                // session stays alive instead of promoting to a fatal bridge error.
                Err(_) => return Ok(Some(invalid_params_frame(id, "initialize 参数不合法"))),
            },
            None => InitializeParams::default(),
        };

        if let Some(client_version) = params.protocol_version.as_deref() {
            if client_version != SUPPORTED_PROTOCOL_VERSION {
                let bridge_error = BridgeError::protocol_version_mismatch(format!(
                    "客户端协议版本 {client_version} 与本端 {SUPPORTED_PROTOCOL_VERSION} 不兼容"
                ));
                let response = RpcResponse::failure(
                    id,
                    CODE_INVALID_REQUEST,
                    bridge_error.code.default_message(),
                    Some(bridge_error.to_envelope()),
                );
                return Ok(Some(serialize_response(&response)));
            }
        }

        self.initialized = true;
        let result = InitializeResult {
            protocol_version: SUPPORTED_PROTOCOL_VERSION.to_string(),
            capabilities: ServerCapabilities {
                tools: ToolsCapability {
                    list_changed: Some(false),
                },
            },
            server_info: ServerInfo {
                name: "creator-os-mcp".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
        };
        let response = RpcResponse::success(id, to_json_value(&result));
        Ok(Some(serialize_response(&response)))
    }

    fn require_initialized(&self, id: &Option<Value>) -> Option<String> {
        if self.initialized {
            return None;
        }
        let response = RpcResponse::failure(
            id.clone(),
            CODE_INVALID_REQUEST,
            "会话尚未完成 initialize 握手",
            None,
        );
        Some(serialize_response(&response))
    }

    fn handle_tools_list(&self, id: Option<Value>) -> Result<Option<String>, BridgeError> {
        if let Some(response) = self.require_initialized(&id) {
            return Ok(Some(response));
        }
        let tools: Vec<Value> = self
            .registry
            .list()
            .into_iter()
            .map(|tool| to_json_value(&tool))
            .collect();
        let result = serde_json::json!({ "tools": tools });
        Ok(Some(serialize_response(&RpcResponse::success(id, result))))
    }

    fn handle_tools_call(
        &self,
        id: Option<Value>,
        params: Option<Value>,
    ) -> Result<Option<String>, BridgeError> {
        if let Some(response) = self.require_initialized(&id) {
            return Ok(Some(response));
        }

        let params: CallToolParams = match params {
            Some(value) => match serde_json::from_value::<CallToolParams>(value) {
                Ok(params) => params,
                // Bad parameter shape is a frame-local validation failure: the
                // session stays alive instead of promoting to a fatal bridge error.
                Err(_) => return Ok(Some(invalid_params_frame(id, "tools/call 参数不合法"))),
            },
            None => {
                let response = RpcResponse::failure(
                    id.clone(),
                    CODE_INVALID_PARAMS,
                    "缺少 tools/call 参数",
                    None,
                );
                return Ok(Some(serialize_response(&response)));
            }
        };

        match self.registry.call_with_context(
            &params.name,
            params.arguments.as_ref(),
            &self.context,
        ) {
            Ok(result) => {
                let correlation_id = TraceId::generate();
                let request_id = id.clone().map(|value| value.to_string());
                let data = to_json_value(&result);
                let envelope = serde_json::json!({
                    "schema_version": SCHEMA_VERSION,
                    "ok": true,
                    "data": data,
                    "meta": {
                        "request_id": request_id,
                        "correlation_id": correlation_id.as_str(),
                    },
                });
                let wrapped = CallToolResult {
                    content: result.content,
                    is_error: false,
                    structured_content: Some(envelope),
                };
                let response = RpcResponse::success(id, to_json_value(&wrapped));
                Ok(Some(serialize_response(&response)))
            }
            Err(error) => Ok(Some(serialize_response(&Self::error_response(id, &error)))),
        }
    }

    /// Builds the MCP `tools/call` error response from a business [`AppError`].
    fn error_response(id: Option<Value>, error: &AppError) -> RpcResponse {
        let envelope = validation_envelope(error);
        let result = CallToolResult {
            content: vec![ContentItem::Text {
                text: error.message.clone(),
            }],
            is_error: true,
            structured_content: Some(envelope),
        };
        RpcResponse::success(id, to_json_value(&result))
    }
}

/// Renders an [`AppError`] into the docs/07 §3.4 structured error envelope.
fn validation_envelope(error: &AppError) -> Value {
    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "ok": false,
        "error": {
            "code": error.code,
            "message": error.message,
            "details": error.details,
            "trace_id": error.trace_id.clone(),
        },
    })
}

/// Builds a frame-local `-32602` invalid-params response carrying the frozen
/// `VALIDATION_FAILED` §3.4 envelope. A bad parameter frame is answered on the
/// current frame only; it never promotes to a fatal [`BridgeError`] that would
/// terminate the session.
fn invalid_params_frame(id: Option<Value>, message: &str) -> String {
    let error = AppError::new(
        ErrorCode::VALIDATION_FAILED,
        message,
        None,
        TraceId::generate(),
    );
    let response = RpcResponse::failure(
        id,
        CODE_INVALID_PARAMS,
        message.to_string(),
        Some(validation_envelope(&error)),
    );
    serialize_response(&response)
}

/// Serializes a value into JSON, falling back to [`Value::Null`] when our own
/// DTO cannot be serialized. Our DTOs derive [`serde::Serialize`] and hold only
/// JSON-shaped fields; this guard keeps a recoverable frame from panicking.
fn to_json_value<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// Serializes a response to one compact JSON line. A serialization failure is
/// rendered as a minimal `-32603` internal-error envelope instead of panicking.
fn serialize_response(response: &RpcResponse) -> String {
    serde_json::to_string(response).unwrap_or_else(|_| {
        let fallback = RpcResponse::failure(
            response.id.clone(),
            CODE_INTERNAL_ERROR,
            "内部序列化错误",
            None,
        );
        serde_json::to_string(&fallback).unwrap_or_else(|_| {
            r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"internal error"}}"#
                .to_string()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::CODE_METHOD_NOT_FOUND;

    fn parse_line(line: &str) -> Value {
        serde_json::from_str(line).expect("response is valid JSON")
    }

    #[test]
    fn initialize_answers_handshake_and_declares_tools_only() {
        let mut session = McpSession::default();
        let raw = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","clientInfo":{"name":"doubao"}}}"#;
        let line = session.handle_frame(raw).expect("ok").expect("response");
        let resp = parse_line(&line);
        let result = resp["result"].clone();
        assert_eq!(
            result["protocolVersion"],
            Value::from(SUPPORTED_PROTOCOL_VERSION)
        );
        assert!(result["capabilities"].get("tools").is_some());
        assert!(result["capabilities"].get("resources").is_none());
        assert!(result["capabilities"].get("prompts").is_none());
        assert_eq!(result["serverInfo"]["name"], Value::from("creator-os-mcp"));
    }

    #[test]
    fn initialize_rejects_incompatible_protocol_version() {
        let mut session = McpSession::default();
        let raw = r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2024-01-01"}}"#;
        let line = session.handle_frame(raw).expect("ok").expect("response");
        let resp = parse_line(&line);
        let error = resp["error"].clone();
        let envelope = error["data"].clone();
        assert_eq!(
            envelope["error"]["code"],
            Value::from("PROTOCOL_VERSION_MISMATCH")
        );
    }

    #[test]
    fn initialized_notification_has_no_response() {
        let mut session = McpSession::default();
        let raw = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert!(session.handle_frame(raw).expect("ok").is_none());
    }

    #[test]
    fn tools_list_before_handshake_is_rejected() {
        let mut session = McpSession::default();
        let raw = r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#;
        let line = session.handle_frame(raw).expect("ok").expect("response");
        let resp = parse_line(&line);
        assert!(!resp["error"].is_null());
    }

    #[test]
    fn tools_list_after_handshake_returns_empty_set() {
        let mut session = McpSession::default();
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#;
        session.handle_frame(init).expect("ok");
        let raw = r#"{"jsonrpc":"2.0","id":4,"method":"tools/list"}"#;
        let line = session.handle_frame(raw).expect("ok").expect("response");
        let resp = parse_line(&line);
        let tools = resp["result"]["tools"].clone();
        assert!(tools.as_array().expect("tools array").is_empty());
    }

    #[test]
    fn tools_call_unknown_tool_returns_not_found_envelope() {
        let mut session = McpSession::default();
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#;
        session.handle_frame(init).expect("ok");
        let raw = r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"project_query","arguments":{}}}"#;
        let line = session.handle_frame(raw).expect("ok").expect("response");
        let resp = parse_line(&line);
        let result = resp["result"].clone();
        assert_eq!(result["isError"], Value::Bool(true));
        let structured = result["structuredContent"].clone();
        assert_eq!(structured["ok"], Value::Bool(false));
        assert_eq!(structured["error"]["code"], Value::from("NOT_FOUND"));
        assert!(structured["error"]["trace_id"].as_str().is_some());
    }

    #[test]
    fn unknown_method_is_method_not_found() {
        let mut session = McpSession::default();
        let raw = r#"{"jsonrpc":"2.0","id":6,"method":"resources/list"}"#;
        let line = session.handle_frame(raw).expect("ok").expect("response");
        let resp = parse_line(&line);
        let error = resp["error"].clone();
        assert_eq!(error["code"], Value::from(CODE_METHOD_NOT_FOUND));
    }

    #[test]
    fn malformed_json_is_parse_error() {
        let mut session = McpSession::default();
        let line = session
            .handle_frame("{not json")
            .expect("ok")
            .expect("response");
        let resp = parse_line(&line);
        let error = resp["error"].clone();
        assert_eq!(error["code"], Value::from(CODE_PARSE_ERROR));
    }

    #[test]
    fn tools_call_without_params_is_invalid_params() {
        let mut session = McpSession::default();
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#;
        session.handle_frame(init).expect("ok");
        let raw = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call"}"#;
        let line = session.handle_frame(raw).expect("ok").expect("response");
        let resp = parse_line(&line);
        let error = resp["error"].clone();
        assert_eq!(error["code"], Value::from(CODE_INVALID_PARAMS));
    }

    #[test]
    fn initialize_bad_params_answers_invalid_params_and_session_recovers() {
        let mut session = McpSession::default();
        // `params` is a string, not the initialize object: frame-local -32602.
        let bad_init = r#"{"jsonrpc":"2.0","id":8,"method":"initialize","params":"not-an-object"}"#;
        let line = session
            .handle_frame(bad_init)
            .expect("ok")
            .expect("response");
        let resp = parse_line(&line);
        let error = resp["error"].clone();
        assert_eq!(error["code"], Value::from(CODE_INVALID_PARAMS));
        let envelope = error["data"].clone();
        assert_eq!(envelope["error"]["code"], Value::from("VALIDATION_FAILED"));
        assert!(envelope["error"]["trace_id"].as_str().is_some());

        // The session survived: a fresh handshake still completes, then tools/list works.
        let good_init = r#"{"jsonrpc":"2.0","id":9,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#;
        let line = session
            .handle_frame(good_init)
            .expect("ok")
            .expect("response");
        let resp = parse_line(&line);
        assert!(resp["result"].get("protocolVersion").is_some());

        let list = r#"{"jsonrpc":"2.0","id":10,"method":"tools/list"}"#;
        let line = session.handle_frame(list).expect("ok").expect("response");
        let resp = parse_line(&line);
        assert!(resp["result"]["tools"].as_array().is_some());
    }

    #[test]
    fn tools_call_bad_params_answers_invalid_params_and_session_recovers() {
        let mut session = McpSession::default();
        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#;
        session.handle_frame(init).expect("ok");

        // `params.name` has the wrong type (number, not string): frame-local -32602.
        let bad_call = r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":123,"arguments":{}}}"#;
        let line = session
            .handle_frame(bad_call)
            .expect("ok")
            .expect("response");
        let resp = parse_line(&line);
        let error = resp["error"].clone();
        assert_eq!(error["code"], Value::from(CODE_INVALID_PARAMS));
        let envelope = error["data"].clone();
        assert_eq!(envelope["error"]["code"], Value::from("VALIDATION_FAILED"));

        // The session survived: a subsequent normal call still reaches the registry.
        let good_call = r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"project_query","arguments":{}}}"#;
        let line = session
            .handle_frame(good_call)
            .expect("ok")
            .expect("response");
        let resp = parse_line(&line);
        assert_eq!(resp["result"]["isError"], Value::Bool(true));
        assert_eq!(
            resp["result"]["structuredContent"]["error"]["code"],
            Value::from("NOT_FOUND")
        );
    }
}
