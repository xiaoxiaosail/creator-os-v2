//! §12.1 第 3、4 项：MCP HTTP 默认关闭且仅监听 127.0.0.1；局域网开启需令牌与
//! 来源白名单；无令牌 / 错令牌被拒绝；MCP 工具无任意 SQL、任意文件路径、任意命令；
//! 工具停用与越权访问被拒绝（docs/16 §7、§6；docs/07 §3.6–3.9）。

use mcp_server::config::McpHttpConfig;
use mcp_server::http::{HttpRequest, McpHttpEndpoint};
use mcp_server::registry::EmptyRegistry;
use mcp_server::session::McpSession;
use mcp_server::tools::{FrozenCatalog, Permission};
use shared::error::ErrorCode;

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

fn request(method: &str, authorization: Option<&str>, body: Vec<u8>) -> HttpRequest {
    HttpRequest {
        method: method.to_string(),
        path: "/mcp".to_string(),
        authorization: authorization.map(str::to_string),
        origin: None,
        remote_addr: Some("127.0.0.1".to_string()),
        accept: None,
        body,
    }
}

#[test]
fn endpoint_disabled_by_default_on_loopback_without_token() {
    let config = McpHttpConfig::default();
    assert!(!config.enabled);
    assert_eq!(config.bind_host, "127.0.0.1");
    assert!(config.token.is_empty());
    assert!(config.validate().is_ok());
    assert!(!config.is_served());
}

#[test]
fn enabled_endpoint_requires_token() {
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
fn lan_bind_requires_origin_allowlist() {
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
fn token_comparison_rejects_missing_and_wrong_accepts_valid() {
    let config = enabled_config("ep-forged-secret");
    assert!(config.token_matches("ep-forged-secret"));
    assert!(!config.token_matches("ep-forged-wrong"));
    assert!(!config.token_matches(""));
    assert!(!McpHttpConfig::default().token_matches("anything"));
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
fn disabled_endpoint_rejects_with_503() {
    let endpoint =
        McpHttpEndpoint::new(McpHttpConfig::default(), |_| McpSession::new(EmptyRegistry));
    let resp = endpoint.handle(&request("POST", Some("Bearer anything"), Vec::new()));
    assert_eq!(resp.status, 503);
}

#[test]
fn missing_and_wrong_token_are_unauthorized() {
    let endpoint = McpHttpEndpoint::new(enabled_config("ep-forged-secret"), |_| {
        McpSession::new(EmptyRegistry)
    });
    assert_eq!(
        endpoint.handle(&request("POST", None, Vec::new())).status,
        401
    );
    assert_eq!(
        endpoint
            .handle(&request("POST", Some("Bearer wrong"), Vec::new()))
            .status,
        401
    );
}

#[test]
fn non_post_method_is_rejected() {
    let endpoint = McpHttpEndpoint::new(enabled_config("ep-forged-secret"), |_| {
        McpSession::new(EmptyRegistry)
    });
    assert_eq!(
        endpoint
            .handle(&request("GET", Some("Bearer ep-forged-secret"), Vec::new()))
            .status,
        405
    );
}

#[test]
fn oversized_body_is_rejected() {
    let endpoint = McpHttpEndpoint::new(enabled_config("ep-forged-secret"), |_| {
        McpSession::new(EmptyRegistry)
    });
    let body = vec![b'x'; 2048];
    assert_eq!(
        endpoint
            .handle(&request("POST", Some("Bearer ep-forged-secret"), body))
            .status,
        413
    );
}

#[test]
fn frozen_catalog_has_no_shell_sql_or_path_tool() {
    let deny = [
        "shell",
        "sql",
        "query_sql",
        "command",
        "spawn",
        "eval",
        "rm_",
        "path",
        "fs_",
        "system",
    ];
    for tool in FrozenCatalog::all() {
        let name = tool.name.to_lowercase();
        let hit = deny.iter().copied().find(|bad| name.contains(bad));
        assert!(hit.is_none(), "冻结工具名 {name} 命中危险类别 {hit:?}");
        // 入参模式不得出现任意文件路径 / SQL / 命令类字段。
        let props = tool.input_schema["properties"].as_object();
        if let Some(props) = props {
            for key in props.keys() {
                let lower = key.to_lowercase();
                assert!(
                    !matches!(lower.as_str(), "path" | "sql" | "command" | "shell" | "cwd"),
                    "工具 {} 入参 {key} 为任意路径/命令类字段",
                    tool.name
                );
            }
        }
    }
}

#[test]
fn frozen_catalog_permissions_are_well_formed() {
    assert_eq!(FrozenCatalog::len(), 17);
    for tool in FrozenCatalog::all() {
        assert!(!tool.version.is_empty());
        assert!(matches!(
            tool.permission,
            Permission::Read | Permission::Write | Permission::HighRisk
        ));
        if tool.permission.is_write() {
            assert!(
                tool.input_schema["properties"]["idempotency_key"].is_object(),
                "写工具 {} 应声明幂等键",
                tool.name
            );
        }
    }
}
