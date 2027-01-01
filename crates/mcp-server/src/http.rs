//! Streamable HTTP transport for the MCP adapter (docs/07 §2.2, §2.4, §3.9;
//! docs/16 §7).
//!
//! The endpoint is disabled by default and bound to loopback. Every enabled
//! request carries a bearer token; LAN clients additionally match the origin
//! allowlist. The handler is pure over an [`HttpRequest`]/[`HttpResponse`]
//! pair; the optional [`serve`] loop adapts it to a std loopback listener.
//!
//! This module introduces no HTTP framework crate: request/response framing is
//! handled with the standard library, and JSON-RPC routing stays in
//! [`crate::session::McpSession`].

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use serde_json::{json, Value};

use crate::bridge::BridgeError;
use crate::config::McpHttpConfig;
use crate::policy::CallContext;
use crate::protocol::{
    RpcResponse, CODE_INTERNAL_ERROR, CODE_INVALID_REQUEST, CODE_METHOD_NOT_FOUND, SCHEMA_VERSION,
};
use crate::registry::ToolRegistry;
use crate::session::McpSession;

/// Incoming HTTP request reduced to the fields the policy layer inspects.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub authorization: Option<String>,
    pub origin: Option<String>,
    pub remote_addr: Option<String>,
    pub accept: Option<String>,
    pub body: Vec<u8>,
}

/// Outgoing HTTP response.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    fn json(status: u16, body: Value) -> Self {
        let bytes = serde_json::to_vec(&body).unwrap_or_else(|_| Vec::new());
        Self {
            status,
            headers: vec![(
                "Content-Type".to_string(),
                "application/json; charset=utf-8".to_string(),
            )],
            body: bytes,
        }
    }

    fn sse(status: u16, frame: &str) -> Self {
        let body = format!("data: {frame}\n\n").into_bytes();
        Self {
            status,
            headers: vec![(
                "Content-Type".to_string(),
                "text/event-stream; charset=utf-8".to_string(),
            )],
            body,
        }
    }
}

/// Assembled HTTP endpoint: config + session factory over the caller context.
pub struct McpHttpEndpoint<F, R>
where
    F: Fn(CallContext) -> McpSession<R>,
    R: ToolRegistry,
{
    config: McpHttpConfig,
    session_factory: F,
}

impl<F, R> McpHttpEndpoint<F, R>
where
    F: Fn(CallContext) -> McpSession<R>,
    R: ToolRegistry,
{
    pub fn new(config: McpHttpConfig, session_factory: F) -> Self {
        Self {
            config,
            session_factory,
        }
    }

    /// Read-only access to the validated configuration.
    pub fn config(&self) -> &McpHttpConfig {
        &self.config
    }

    /// Handles one raw request, producing a response. Bad frames never terminate
    /// the listener; every failure is rendered as an envelope on the response.
    pub fn handle(&self, req: &HttpRequest) -> HttpResponse {
        if !self.config.is_served() {
            return HttpResponse::json(
                503,
                json!({
                    "schema_version": SCHEMA_VERSION,
                    "ok": false,
                    "error": {
                        "code": "CORE_UNAVAILABLE",
                        "message": "MCP HTTP 端点未启用",
                        "details": Value::Null,
                        "trace_id": Value::Null,
                    },
                }),
            );
        }

        if req.method.to_uppercase() != "POST" {
            return Self::error_response(
                405,
                CODE_METHOD_NOT_FOUND,
                "仅支持 POST JSON-RPC 请求",
                None,
            );
        }

        // Token check (docs/16 §7): missing, malformed or wrong token → 401.
        let presented = req
            .authorization
            .as_deref()
            .and_then(parse_bearer)
            .unwrap_or_default();
        if !self.config.token_matches(presented) {
            let bridge = BridgeError::invalid_token("访问令牌缺失或无效");
            return Self::error_response(
                401,
                CODE_INVALID_REQUEST,
                bridge.code.default_message(),
                Some(bridge.to_envelope()),
            );
        }

        // Origin / host allowlist for LAN clients (docs/16 §7).
        if !self
            .config
            .origin_allowed(req.origin.as_deref(), req.remote_addr.as_deref())
        {
            return Self::error_response(
                403,
                CODE_INVALID_REQUEST,
                "来源不在允许列表内",
                Some(json!({
                    "schema_version": SCHEMA_VERSION,
                    "ok": false,
                    "error": {
                        "code": "PERMISSION_DENIED",
                        "message": "来源不在允许列表内",
                        "details": Value::Null,
                        "trace_id": Value::Null,
                    },
                })),
            );
        }

        if req.body.len() as u64 > self.config.max_body_bytes {
            return Self::error_response(
                413,
                CODE_INVALID_REQUEST,
                "请求体超出大小限制",
                Some(json!({
                    "schema_version": SCHEMA_VERSION,
                    "ok": false,
                    "error": {
                        "code": "PAYLOAD_TOO_LARGE",
                        "message": "请求体超出大小限制",
                        "details": { "max_body_bytes": self.config.max_body_bytes },
                        "trace_id": Value::Null,
                    },
                })),
            );
        }

        let context = CallContext {
            client_id: req.origin.clone(),
            approval_id: None,
            remote_addr: req.remote_addr.clone(),
        };
        let mut session = (self.session_factory)(context);

        let body = String::from_utf8_lossy(&req.body);
        match session.handle_frame(body.trim()) {
            Ok(None) => HttpResponse {
                status: 204,
                headers: Vec::new(),
                body: Vec::new(),
            },
            Ok(Some(frame)) => {
                let wants_sse = req
                    .accept
                    .as_deref()
                    .map(|accept| accept.contains("text/event-stream"))
                    .unwrap_or(false);
                if wants_sse {
                    HttpResponse::sse(200, &frame)
                } else {
                    let bytes = frame.into_bytes();
                    HttpResponse {
                        status: 200,
                        headers: vec![(
                            "Content-Type".to_string(),
                            "application/json; charset=utf-8".to_string(),
                        )],
                        body: bytes,
                    }
                }
            }
            Err(bridge) => Self::error_response(
                502,
                CODE_INTERNAL_ERROR,
                bridge.code.default_message(),
                Some(bridge.to_envelope()),
            ),
        }
    }

    fn error_response(status: u16, code: i32, message: &str, data: Option<Value>) -> HttpResponse {
        let response = RpcResponse::failure(None, code, message.to_string(), data);
        let bytes = serde_json::to_vec(&response).unwrap_or_else(|_| Vec::new());
        HttpResponse {
            status,
            headers: vec![(
                "Content-Type".to_string(),
                "application/json; charset=utf-8".to_string(),
            )],
            body: bytes,
        }
    }
}

/// Extracts the bearer token from an `Authorization` header value.
fn parse_bearer(header: &str) -> Option<&str> {
    let trimmed = header.trim();
    let token = trimmed
        .strip_prefix("Bearer ")
        .or_else(|| trimmed.strip_prefix("bearer "))?;
    let token = token.trim();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// Serves accepted connections on a std loopback listener. Each connection is
/// handled on its own thread; a malformed request closes that connection only.
///
/// The caller is responsible for binding `listener` to 127.0.0.1 (or to a
/// validated LAN address after config validation). This loop is started on
/// demand by the composition root when the endpoint is enabled.
pub fn serve<F, R>(listener: TcpListener, endpoint: McpHttpEndpoint<F, R>)
where
    F: Fn(CallContext) -> McpSession<R> + Send + Sync + 'static,
    R: ToolRegistry + Send + Sync + 'static,
{
    let endpoint = std::sync::Arc::new(endpoint);
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let endpoint = std::sync::Arc::clone(&endpoint);
        std::thread::spawn(move || {
            if let Ok(request) = read_request(&mut stream) {
                let response = endpoint.handle(&request);
                let _ = write_response(&mut stream, &response);
            }
        });
    }
}

/// Reads a minimal HTTP/1.1 request (request line + headers + Content-Length
/// body) from a stream.
fn read_request(stream: &mut TcpStream) -> std::io::Result<HttpRequest> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
        if head.len() >= 4 && &head[head.len() - 4..] == b"\r\n\r\n" {
            break;
        }
    }
    let header_end = head.len() - 4;

    let head_text = String::from_utf8_lossy(&head[..header_end]);
    let mut lines = head_text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let path = parts.next().unwrap_or("/").to_string();

    let mut authorization = None;
    let mut origin = None;
    let mut accept = None;
    let mut content_length: usize = 0;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim().to_string();
        match name.to_lowercase().as_str() {
            "authorization" => authorization = Some(value),
            "origin" => origin = Some(value),
            "accept" => accept = Some(value),
            "content-length" => content_length = value.parse().unwrap_or(0),
            _ => {}
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        stream.read_exact(&mut body)?;
    }

    let remote_addr = stream.peer_addr().ok().map(|addr| addr.to_string());

    Ok(HttpRequest {
        method,
        path,
        authorization,
        origin,
        remote_addr,
        accept,
        body,
    })
}

/// Writes a minimal HTTP/1.1 response.
fn write_response(stream: &mut impl Write, response: &HttpResponse) -> std::io::Result<()> {
    let reason = match response.status {
        200 => "OK",
        204 => "No Content",
        401 => "Unauthorized",
        403 => "Forbidden",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "OK",
    };
    let mut head = format!("HTTP/1.1 {} {reason}\r\n", response.status);
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n", response.body.len()));
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::EmptyRegistry;

    fn disabled_endpoint(
    ) -> McpHttpEndpoint<fn(CallContext) -> McpSession<EmptyRegistry>, EmptyRegistry> {
        McpHttpEndpoint::new(McpHttpConfig::default(), |_| McpSession::new(EmptyRegistry))
    }

    fn enabled_config(token: &str) -> McpHttpConfig {
        McpHttpConfig {
            enabled: true,
            bind_host: "127.0.0.1".to_string(),
            token: token.to_string(),
            origin_allowlist: Vec::new(),
            max_body_bytes: 1024,
            rate_limit_per_minute: 100,
        }
    }

    #[test]
    fn disabled_endpoint_answers_503() {
        let endpoint = disabled_endpoint();
        let req = HttpRequest {
            method: "POST".to_string(),
            path: "/mcp".to_string(),
            authorization: Some("Bearer t".to_string()),
            origin: None,
            remote_addr: Some("127.0.0.1".to_string()),
            accept: None,
            body: Vec::new(),
        };
        let resp = endpoint.handle(&req);
        assert_eq!(resp.status, 503);
    }

    #[test]
    fn missing_token_is_unauthorized() {
        let endpoint =
            McpHttpEndpoint::new(enabled_config("secret"), |_| McpSession::new(EmptyRegistry));
        let req = HttpRequest {
            method: "POST".to_string(),
            path: "/mcp".to_string(),
            authorization: None,
            origin: None,
            remote_addr: Some("127.0.0.1".to_string()),
            accept: None,
            body: Vec::new(),
        };
        assert_eq!(endpoint.handle(&req).status, 401);
    }

    #[test]
    fn wrong_token_is_unauthorized() {
        let endpoint =
            McpHttpEndpoint::new(enabled_config("secret"), |_| McpSession::new(EmptyRegistry));
        let req = HttpRequest {
            method: "POST".to_string(),
            path: "/mcp".to_string(),
            authorization: Some("Bearer wrong".to_string()),
            origin: None,
            remote_addr: Some("127.0.0.1".to_string()),
            accept: None,
            body: Vec::new(),
        };
        assert_eq!(endpoint.handle(&req).status, 401);
    }

    #[test]
    fn non_post_is_method_not_allowed() {
        let endpoint =
            McpHttpEndpoint::new(enabled_config("secret"), |_| McpSession::new(EmptyRegistry));
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/mcp".to_string(),
            authorization: Some("Bearer secret".to_string()),
            origin: None,
            remote_addr: Some("127.0.0.1".to_string()),
            accept: None,
            body: Vec::new(),
        };
        assert_eq!(endpoint.handle(&req).status, 405);
    }

    #[test]
    fn oversized_body_is_rejected() {
        let endpoint =
            McpHttpEndpoint::new(enabled_config("secret"), |_| McpSession::new(EmptyRegistry));
        let req = HttpRequest {
            method: "POST".to_string(),
            path: "/mcp".to_string(),
            authorization: Some("Bearer secret".to_string()),
            origin: None,
            remote_addr: Some("127.0.0.1".to_string()),
            accept: None,
            body: vec![b'x'; 2048],
        };
        assert_eq!(endpoint.handle(&req).status, 413);
    }

    #[test]
    fn valid_token_routes_into_session() {
        let endpoint =
            McpHttpEndpoint::new(enabled_config("secret"), |_| McpSession::new(EmptyRegistry));
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#;
        let req = HttpRequest {
            method: "POST".to_string(),
            path: "/mcp".to_string(),
            authorization: Some("Bearer secret".to_string()),
            origin: None,
            remote_addr: Some("127.0.0.1".to_string()),
            accept: None,
            body: body.as_bytes().to_vec(),
        };
        let resp = endpoint.handle(&req);
        assert_eq!(resp.status, 200);
        let parsed: Value = serde_json::from_slice(&resp.body).expect("json response");
        assert!(parsed["result"].get("protocolVersion").is_some());
    }

    #[test]
    fn sse_accept_wraps_frame_as_event_stream() {
        let endpoint =
            McpHttpEndpoint::new(enabled_config("secret"), |_| McpSession::new(EmptyRegistry));
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#;
        let req = HttpRequest {
            method: "POST".to_string(),
            path: "/mcp".to_string(),
            authorization: Some("Bearer secret".to_string()),
            origin: None,
            remote_addr: Some("127.0.0.1".to_string()),
            accept: Some("text/event-stream".to_string()),
            body: body.as_bytes().to_vec(),
        };
        let resp = endpoint.handle(&req);
        assert_eq!(resp.status, 200);
        let content_type = resp.headers.first().expect("content-type");
        assert!(content_type.1.contains("text/event-stream"));
        assert!(resp.body.starts_with(b"data: "));
    }
}
