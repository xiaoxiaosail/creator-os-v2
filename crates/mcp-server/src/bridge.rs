//! Runtime bridge descriptor and sidecar↔core transport errors (docs/07 §2.4,
//! docs/06 §10.4, docs/16 §6 / §7).
//!
//! The core writes `runtime/mcp_bridge.json` on startup; the sidecar reads it to
//! reach the running core over the local loopback. The sidecar never opens a
//! database connection and never persists the bridge token.
//!
//! The three bridge-level error codes (`CORE_UNAVAILABLE`, `INVALID_TOKEN`,
//! `PROTOCOL_VERSION_MISMATCH`) are transport-level MCP errors defined by
//! docs/07 §2.4; they are intentionally NOT added to the frozen business
//! [`shared::error::ErrorCode`] catalog, which remains the union of
//! docs/06 §13.1 and docs/17 §3.3.

use serde::Deserialize;
use serde_json::Value;
use shared::trace::TraceId;

/// MCP protocol version this build speaks (negotiated during `initialize`).
pub const SUPPORTED_PROTOCOL_VERSION: &str = "2025-03-26";

/// Fixed loopback host for the sidecar→core bridge (docs/16 §7: loopback only).
pub const LOOPBACK_HOST: &str = "127.0.0.1";

/// Runtime description published by the core at `runtime/mcp_bridge.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BridgeDescriptor {
    /// Core process id that published this descriptor.
    pub pid: i32,
    /// Loopback port the core MCP bridge listens on.
    pub port: u16,
    /// Random per-startup bearer token; held in memory only, never logged.
    pub token: String,
    /// MCP protocol version advertised by the core.
    #[serde(rename = "protocol_version")]
    pub protocol_version: String,
    /// ISO-8601 UTC timestamp when the core started.
    #[serde(rename = "started_at")]
    pub started_at: String,
}

impl BridgeDescriptor {
    /// Parses and validates a descriptor from a JSON value.
    ///
    /// Returns [`BridgeError::descriptor_invalid`] when a required field is
    /// missing, empty or out of range.
    pub fn from_value(value: &Value) -> Result<Self, BridgeError> {
        let descriptor: BridgeDescriptor = serde_json::from_value(value.clone())
            .map_err(|_| BridgeError::descriptor_invalid("桥接描述文件结构不合法"))?;
        if descriptor.pid <= 0 {
            return Err(BridgeError::descriptor_invalid("pid 非法"));
        }
        if descriptor.port == 0 {
            return Err(BridgeError::descriptor_invalid("port 非法"));
        }
        if descriptor.token.trim().is_empty() {
            return Err(BridgeError::descriptor_invalid("token 缺失"));
        }
        if descriptor.protocol_version.trim().is_empty() {
            return Err(BridgeError::descriptor_invalid("protocol_version 缺失"));
        }
        if descriptor.started_at.trim().is_empty() {
            return Err(BridgeError::descriptor_invalid("started_at 缺失"));
        }
        Ok(descriptor)
    }

    /// Loopback endpoint the sidecar dials to reach the core.
    pub fn loopback_endpoint(&self) -> String {
        format!("{LOOPBACK_HOST}:{}", self.port)
    }

    /// Negotiates the MCP protocol version against this build's supported version.
    pub fn ensure_version_compatible(&self) -> Result<(), BridgeError> {
        if self.protocol_version != SUPPORTED_PROTOCOL_VERSION {
            return Err(BridgeError::protocol_version_mismatch(format!(
                "核心服务协议版本 {} 与本端 {} 不兼容",
                self.protocol_version, SUPPORTED_PROTOCOL_VERSION
            )));
        }
        Ok(())
    }
}

/// Bridge-level transport error classification (docs/07 §2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeCode {
    /// Core is unreachable (descriptor missing, process down, connection refused).
    CoreUnavailable,
    /// Bridge token is missing or rejected by the core.
    InvalidToken,
    /// Negotiated MCP protocol version is incompatible.
    ProtocolVersionMismatch,
    /// Descriptor file exists but is malformed or out of range.
    DescriptorInvalid,
}

impl BridgeCode {
    /// Stable `UPPER_SNAKE_CASE` code exposed over MCP.
    pub fn code(self) -> &'static str {
        match self {
            Self::CoreUnavailable => "CORE_UNAVAILABLE",
            Self::InvalidToken => "INVALID_TOKEN",
            Self::ProtocolVersionMismatch => "PROTOCOL_VERSION_MISMATCH",
            Self::DescriptorInvalid => "VALIDATION_FAILED",
        }
    }

    pub fn default_message(self) -> &'static str {
        match self {
            Self::CoreUnavailable => "无法连接 Creator OS 核心服务，请先启动应用",
            Self::InvalidToken => "桥接令牌无效",
            Self::ProtocolVersionMismatch => "MCP 协议版本不兼容",
            Self::DescriptorInvalid => "桥接描述文件无效",
        }
    }
}

/// One bridge-level error, rendered into the docs/07 §3.4 error envelope.
#[derive(Debug, Clone)]
pub struct BridgeError {
    pub code: BridgeCode,
    pub message: String,
    pub trace_id: TraceId,
}

impl BridgeError {
    fn new(code: BridgeCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            trace_id: TraceId::generate(),
        }
    }

    pub fn core_unavailable(message: impl Into<String>) -> Self {
        Self::new(BridgeCode::CoreUnavailable, message)
    }

    pub fn invalid_token(message: impl Into<String>) -> Self {
        Self::new(BridgeCode::InvalidToken, message)
    }

    pub fn protocol_version_mismatch(message: impl Into<String>) -> Self {
        Self::new(BridgeCode::ProtocolVersionMismatch, message)
    }

    pub fn descriptor_invalid(message: impl Into<String>) -> Self {
        Self::new(BridgeCode::DescriptorInvalid, message)
    }

    /// Renders the error as the docs/07 §3.4 structured error envelope.
    pub fn to_envelope(&self) -> Value {
        serde_json::json!({
            "schema_version": crate::protocol::SCHEMA_VERSION,
            "ok": false,
            "error": {
                "code": self.code.code(),
                "message": self.message,
                "details": Value::Null,
                "trace_id": self.trace_id.as_str(),
            },
        })
    }
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code.code(), self.message)
    }
}

impl std::error::Error for BridgeError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_value() -> Value {
        serde_json::json!({
            "pid": 12345,
            "port": 47100,
            "token": "random-per-startup-token",
            "protocol_version": SUPPORTED_PROTOCOL_VERSION,
            "started_at": "2027-01-01T08:00:00Z",
        })
    }

    #[test]
    fn accepts_valid_descriptor() {
        let descriptor = BridgeDescriptor::from_value(&valid_value()).expect("valid");
        assert_eq!(descriptor.pid, 12345);
        assert_eq!(
            descriptor.loopback_endpoint(),
            format!("{LOOPBACK_HOST}:47100")
        );
        assert!(descriptor.ensure_version_compatible().is_ok());
    }

    #[test]
    fn rejects_malformed_fields() {
        let mut value = valid_value();
        value["port"] = Value::from(0);
        assert!(matches!(
            BridgeDescriptor::from_value(&value),
            Err(e) if e.code == BridgeCode::DescriptorInvalid
        ));

        let mut value = valid_value();
        value["token"] = Value::String("  ".to_string());
        assert!(matches!(
            BridgeDescriptor::from_value(&value),
            Err(e) if e.code == BridgeCode::DescriptorInvalid
        ));

        let mut value = valid_value();
        value["pid"] = Value::from(-1);
        assert!(matches!(
            BridgeDescriptor::from_value(&value),
            Err(e) if e.code == BridgeCode::DescriptorInvalid
        ));
    }

    #[test]
    fn rejects_protocol_version_mismatch() {
        let mut value = valid_value();
        value["protocol_version"] = Value::String("2024-01-01".to_string());
        let descriptor = BridgeDescriptor::from_value(&value).expect("parses");
        let err = descriptor
            .ensure_version_compatible()
            .expect_err("mismatch");
        assert_eq!(err.code, BridgeCode::ProtocolVersionMismatch);
    }

    #[test]
    fn envelope_carries_code_message_and_trace_id() {
        let err = BridgeError::core_unavailable("核心服务不可达");
        let envelope = err.to_envelope();
        assert_eq!(envelope["ok"], Value::Bool(false));
        assert_eq!(envelope["error"]["code"], Value::from("CORE_UNAVAILABLE"));
        assert!(envelope["error"]["trace_id"].as_str().is_some());
        assert!(envelope["error"]["message"].as_str().is_some());
    }
}
