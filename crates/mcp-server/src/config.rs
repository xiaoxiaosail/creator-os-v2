//! Streamable HTTP endpoint configuration (docs/07 §2.2, §3.9, §8.3; docs/16 §7).
//!
//! The MCP HTTP endpoint is **disabled by default** and bound to the loopback
//! interface. Binding a LAN address requires an explicit opt-in, a non-empty
//! bearer token and a non-empty origin allowlist. Secrets (the token) are held
//! in memory only; they are never logged, persisted to business tables or
//! returned to clients (docs/16 §7).
//!
//! This module is pure configuration: no network, database or file access here.

use serde_json::Value;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

/// Default loopback bind host (docs/07 §2.2, docs/16 §7).
pub const DEFAULT_BIND_HOST: &str = "127.0.0.1";

/// Default maximum request body size (8 MiB). Individual tool field limits are
/// enforced by the tool schema layer; this caps the whole HTTP request.
pub const DEFAULT_MAX_BODY_BYTES: u64 = 8 * 1024 * 1024;

/// Default per-client call quota per sliding window (docs/07 §3.9: default
/// values live in system_settings and may be tuned after load testing).
pub const DEFAULT_RATE_LIMIT_PER_MINUTE: u32 = 120;

/// Setting keys read from `system_settings` (docs/07 §3.9).
pub const SETTING_ENABLED: &str = "mcp.http.enabled";
pub const SETTING_BIND_HOST: &str = "mcp.http.bind_host";
pub const SETTING_TOKEN: &str = "mcp.http.token";
pub const SETTING_ORIGIN_ALLOWLIST: &str = "mcp.http.origin_allowlist";
pub const SETTING_MAX_BODY_BYTES: &str = "mcp.http.max_body_bytes";
pub const SETTING_RATE_LIMIT_PER_MINUTE: &str = "mcp.http.rate_limit_per_minute";

/// MCP HTTP endpoint policy assembled from stored settings and process defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpHttpConfig {
    /// Whether the HTTP endpoint may be started at all. Defaults to `false`.
    pub enabled: bool,
    /// Bind address. Only loopback addresses are allowed without the LAN
    /// opt-in conditions.
    pub bind_host: String,
    /// Bearer token every HTTP request must present. Held in memory only.
    pub token: String,
    /// Allowed `Origin`/`Host` values for LAN clients. Empty on loopback-only.
    pub origin_allowlist: Vec<String>,
    /// Maximum accepted request body size in bytes.
    pub max_body_bytes: u64,
    /// Maximum calls per client per minute sliding window.
    pub rate_limit_per_minute: u32,
}

impl Default for McpHttpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bind_host: DEFAULT_BIND_HOST.to_string(),
            token: String::new(),
            origin_allowlist: Vec::new(),
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
            rate_limit_per_minute: DEFAULT_RATE_LIMIT_PER_MINUTE,
        }
    }
}

impl McpHttpConfig {
    /// Builds a config from a settings key/value map, falling back to defaults.
    ///
    /// Malformed setting values are ignored in favour of the default; structural
    /// validity (token / allowlist requirements) is checked by
    /// [`Self::validate`].
    pub fn from_settings(settings: &[(String, Value)]) -> Self {
        let mut config = Self::default();
        for (key, value) in settings {
            match key.as_str() {
                SETTING_ENABLED => {
                    if let Some(enabled) = value.as_bool() {
                        config.enabled = enabled;
                    }
                }
                SETTING_BIND_HOST => {
                    if let Some(host) = value.as_str() {
                        if !host.trim().is_empty() {
                            config.bind_host = host.trim().to_string();
                        }
                    }
                }
                SETTING_TOKEN => {
                    if let Some(token) = value.as_str() {
                        config.token = token.to_string();
                    }
                }
                SETTING_ORIGIN_ALLOWLIST => {
                    if let Some(list) = value.as_array() {
                        config.origin_allowlist = list
                            .iter()
                            .filter_map(|item| item.as_str().map(str::to_string))
                            .filter(|item| !item.is_empty())
                            .collect();
                    }
                }
                SETTING_MAX_BODY_BYTES => {
                    if let Some(n) = value.as_u64() {
                        if n > 0 {
                            config.max_body_bytes = n;
                        }
                    }
                }
                SETTING_RATE_LIMIT_PER_MINUTE => {
                    if let Some(n) = value.as_u64() {
                        if n > 0 {
                            config.rate_limit_per_minute = n as u32;
                        }
                    }
                }
                _ => {}
            }
        }
        config
    }

    /// Structural validity (docs/07 §8.3, docs/16 §7):
    ///
    /// - A disabled endpoint has no further constraints.
    /// - An enabled endpoint must carry a non-empty token.
    /// - A non-loopback (LAN) bind additionally requires a non-empty origin
    ///   allowlist.
    pub fn validate(&self) -> Result<(), AppError> {
        if !self.enabled {
            return Ok(());
        }
        if self.token.trim().is_empty() {
            return Err(AppError::new(
                ErrorCode::SETTING_INVALID,
                "MCP HTTP 已启用但未配置访问令牌",
                Some(serde_json::json!({ "setting": SETTING_TOKEN })),
                TraceId::generate(),
            ));
        }
        if !is_loopback_host(&self.bind_host) && self.origin_allowlist.is_empty() {
            return Err(AppError::new(
                ErrorCode::SETTING_INVALID,
                "局域网监听必须配置来源白名单",
                Some(serde_json::json!({ "setting": SETTING_ORIGIN_ALLOWLIST })),
                TraceId::generate(),
            ));
        }
        Ok(())
    }

    /// Whether the endpoint is permitted to serve this request after config
    /// validation has passed.
    pub fn is_served(&self) -> bool {
        self.enabled
    }

    /// Constant-time bearer-token comparison (docs/16 §7: token comparison must
    /// not be timing-sensitive). Returns `false` when either side is empty.
    pub fn token_matches(&self, presented: &str) -> bool {
        if self.token.is_empty() || presented.is_empty() {
            return false;
        }
        constant_time_eq(self.token.as_bytes(), presented.as_bytes())
    }

    /// Checks the request `Origin`/`Host` against the allowlist. Loopback
    /// clients are always accepted; LAN clients must match an allowlist entry.
    pub fn origin_allowed(&self, origin: Option<&str>, remote_host: Option<&str>) -> bool {
        if let Some(host) = remote_host {
            if is_loopback_host(host) {
                return true;
            }
        }
        let candidate = origin.or(remote_host).unwrap_or_default();
        if candidate.is_empty() {
            // No origin information on a loopback-only endpoint is acceptable.
            return self.origin_allowlist.is_empty();
        }
        self.origin_allowlist
            .iter()
            .any(|allowed| allowed == candidate)
    }
}

/// Loopback host check: IPv4 loopback range, IPv6 loopback or `localhost`.
fn is_loopback_host(host: &str) -> bool {
    let host = host.trim().to_lowercase();
    if host == "localhost" {
        return true;
    }
    if host.starts_with("::1") {
        return true;
    }
    // The 127.0.0.0/8 loopback range: any `127.<octet>.<octet>.<octet>`.
    if host.starts_with("127.") {
        return true;
    }
    false
}

/// Length-prefixed constant-time byte equality; no early exit on mismatch.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn default_is_disabled_loopback_without_token() {
        let config = McpHttpConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.bind_host, DEFAULT_BIND_HOST);
        assert!(config.token.is_empty());
        assert!(config.validate().is_ok());
        assert!(!config.is_served());
    }

    #[test]
    fn from_settings_falls_back_to_defaults() {
        let settings = vec![(SETTING_ENABLED.to_string(), json!(true))];
        let config = McpHttpConfig::from_settings(&settings);
        assert!(config.enabled);
        assert_eq!(config.bind_host, DEFAULT_BIND_HOST);
        assert_eq!(config.max_body_bytes, DEFAULT_MAX_BODY_BYTES);
    }

    #[test]
    fn enabled_loopback_requires_token() {
        let config = McpHttpConfig {
            enabled: true,
            bind_host: "127.0.0.1".to_string(),
            token: String::new(),
            origin_allowlist: Vec::new(),
            ..Default::default()
        };
        let err = config.validate().expect_err("token required");
        assert_eq!(err.code, ErrorCode::SETTING_INVALID.code);
    }

    #[test]
    fn lan_bind_requires_allowlist() {
        let config = McpHttpConfig {
            enabled: true,
            bind_host: "192.168.1.20".to_string(),
            token: "t".to_string(),
            origin_allowlist: Vec::new(),
            ..Default::default()
        };
        let err = config.validate().expect_err("allowlist required");
        assert_eq!(err.code, ErrorCode::SETTING_INVALID.code);
    }

    #[test]
    fn enabled_loopback_with_token_is_valid() {
        let config = McpHttpConfig {
            enabled: true,
            bind_host: "127.0.0.1".to_string(),
            token: "secret".to_string(),
            origin_allowlist: Vec::new(),
            ..Default::default()
        };
        config.validate().expect("valid loopback config");
    }

    #[test]
    fn token_matches_constant_time_and_rejects_empty() {
        let config = McpHttpConfig {
            enabled: true,
            token: "abc-def".to_string(),
            ..Default::default()
        };
        assert!(config.token_matches("abc-def"));
        assert!(!config.token_matches("abc-deg"));
        assert!(!config.token_matches(""));
        assert!(!config.token_matches("abc-def-extra"));
        let empty = McpHttpConfig::default();
        assert!(!empty.token_matches("anything"));
    }

    #[test]
    fn origin_allowlist_blocks_unknown_lan_origin() {
        let config = McpHttpConfig {
            enabled: true,
            bind_host: "192.168.1.20".to_string(),
            token: "t".to_string(),
            origin_allowlist: vec!["https://studio.local".to_string()],
            ..Default::default()
        };
        assert!(config.origin_allowed(Some("https://studio.local"), None));
        assert!(!config.origin_allowed(Some("https://evil.example"), None));
        assert!(config.origin_allowed(None, Some("127.0.0.1")));
    }

    #[test]
    fn malformed_setting_values_are_ignored() {
        let settings = vec![
            (SETTING_ENABLED.to_string(), json!("yes")),
            (SETTING_MAX_BODY_BYTES.to_string(), json!("large")),
            (SETTING_RATE_LIMIT_PER_MINUTE.to_string(), json!(0)),
        ];
        let config = McpHttpConfig::from_settings(&settings);
        assert!(!config.enabled);
        assert_eq!(config.max_body_bytes, DEFAULT_MAX_BODY_BYTES);
        assert_eq!(config.rate_limit_per_minute, DEFAULT_RATE_LIMIT_PER_MINUTE);
    }
}
