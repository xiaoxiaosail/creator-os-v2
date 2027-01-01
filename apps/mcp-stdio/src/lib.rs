//! Creator OS MCP STDIO sidecar (card W3-05).
//!
//! The sidecar is spawned by an external MCP client over STDIO. It reads the
//! core's runtime bridge descriptor (`runtime/mcp_bridge.json`), validates the
//! protocol version and runs the STDIO MCP session. It does not connect to the
//! database and contains no business logic (docs/06 §2.3, §10.3; docs/07 §1.3,
//! §2.4). The concrete loopback dial to the core MCP bridge lands with W3-06.

use std::io::{BufRead, Read, Write};
use std::path::Path;

use mcp_server::{BridgeDescriptor, BridgeError, McpSession, ToolRegistry};

/// Re-exported error type referenced by the sidecar entrypoint.
pub use mcp_server::BridgeError as SidecarError;

/// Re-exported placeholder registry used by the entrypoint.
pub use mcp_server::EmptyRegistry;

/// Environment variable overriding the bridge descriptor path.
pub const BRIDGE_PATH_ENV: &str = "CREATOR_OS_MCP_BRIDGE_JSON";
/// Default descriptor path relative to the sidecar working directory.
pub const DEFAULT_BRIDGE_PATH: &str = "runtime/mcp_bridge.json";

/// Resolves the bridge descriptor path: explicit env var, otherwise the default.
pub fn resolve_bridge_path() -> String {
    std::env::var(BRIDGE_PATH_ENV).unwrap_or_else(|_| DEFAULT_BRIDGE_PATH.to_string())
}

/// Loads and validates the bridge descriptor from disk.
///
/// A missing or unreadable file means the core is not running (docs/07 §2.4:
/// `CORE_UNAVAILABLE`); a malformed descriptor surfaces the descriptor-invalid
/// bridge error; an incompatible protocol version surfaces
/// `PROTOCOL_VERSION_MISMATCH`.
fn load_descriptor(path: &Path) -> Result<BridgeDescriptor, BridgeError> {
    let text = std::fs::read_to_string(path).map_err(|_| {
        BridgeError::core_unavailable("无法读取运行时桥接描述文件，核心服务可能未启动")
    })?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| BridgeError::core_unavailable("运行时桥接描述文件不是合法 JSON"))?;
    let descriptor = BridgeDescriptor::from_value(&value)?;
    descriptor.ensure_version_compatible()?;
    Ok(descriptor)
}

/// Runs the STDIO session over the given reader/writer.
///
/// The descriptor is read once at startup; subsequent frames are routed through
/// the MCP session. A fatal bridge error is written to the output as the
/// docs/07 §3.4 envelope and returned to the caller.
pub fn run_session<R, I, O>(
    registry: R,
    input: I,
    output: O,
    bridge_path: &Path,
) -> Result<(), BridgeError>
where
    R: ToolRegistry,
    I: Read,
    O: Write,
{
    let _descriptor = load_descriptor(bridge_path)?;

    let mut session = McpSession::new(registry);
    let mut reader = std::io::BufReader::new(input);
    let mut writer = output;

    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|_| BridgeError::core_unavailable("读取 STDIO 输入失败"))?;
        if read == 0 {
            break;
        }
        match session.handle_frame(&line) {
            Ok(Some(response)) => {
                writeln!(writer, "{response}")
                    .map_err(|_| BridgeError::core_unavailable("写入 STDIO 响应失败"))?;
            }
            Ok(None) => {}
            Err(bridge) => {
                let envelope = bridge.to_envelope();
                let envelope_line =
                    serde_json::to_string(&envelope).unwrap_or_else(|_| String::from("{}"));
                let _ = writeln!(writer, "{envelope_line}");
                return Err(bridge);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcp_server::{EmptyRegistry, SUPPORTED_PROTOCOL_VERSION};
    use std::path::PathBuf;

    fn write_descriptor(dir: &Path, name: &str, protocol_version: &str) -> PathBuf {
        let path = dir.join(name);
        let descriptor = serde_json::json!({
            "pid": std::process::id() as i32,
            "port": 47100,
            "token": "test-token-not-logged",
            "protocol_version": protocol_version,
            "started_at": "2027-01-01T08:00:00Z",
        });
        std::fs::write(
            &path,
            serde_json::to_string(&descriptor).expect("serialize"),
        )
        .expect("write descriptor");
        path
    }

    #[test]
    fn stdio_round_trip_initialize_and_tools_list() {
        let dir = std::env::temp_dir();
        let path = write_descriptor(
            &dir,
            "mcp-bridge-roundtrip.json",
            SUPPORTED_PROTOCOL_VERSION,
        );
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            "\n",
        );
        let mut output = Vec::new();
        run_session(EmptyRegistry, input.as_bytes(), &mut output, &path).expect("session ok");
        let _ = std::fs::remove_file(&path);

        let text = String::from_utf8(output).expect("utf8");
        let responses: Vec<serde_json::Value> = text
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_str(line).expect("response json"))
            .collect();
        assert_eq!(responses.len(), 2);
        assert_eq!(
            responses[0]["result"]["protocolVersion"],
            serde_json::Value::from(SUPPORTED_PROTOCOL_VERSION)
        );
        assert!(responses[1]["result"]["tools"]
            .as_array()
            .expect("tools")
            .is_empty());
    }

    #[test]
    fn bad_param_frame_does_not_terminate_session() {
        let dir = std::env::temp_dir();
        let path = write_descriptor(&dir, "mcp-bridge-badframe.json", SUPPORTED_PROTOCOL_VERSION);
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":"not-an-object"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":123,"arguments":{}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"project_query","arguments":{}}}"#,
            "\n",
        );
        let mut output = Vec::new();
        run_session(EmptyRegistry, input.as_bytes(), &mut output, &path)
            .expect("session survives bad parameter frames");
        let _ = std::fs::remove_file(&path);

        let text = String::from_utf8(output).expect("utf8");
        let responses: Vec<serde_json::Value> = text
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_str(line).expect("response json"))
            .collect();
        // Five frames in, five responses out: the bad frames did not abort the loop.
        assert_eq!(responses.len(), 5);
        assert_eq!(
            responses[0]["error"]["code"],
            serde_json::Value::from(-32602)
        );
        assert!(responses[1]["result"].get("protocolVersion").is_some());
        assert!(responses[2]["result"]["tools"]
            .as_array()
            .expect("tools")
            .is_empty());
        assert_eq!(
            responses[3]["error"]["code"],
            serde_json::Value::from(-32602)
        );
        assert_eq!(
            responses[4]["result"]["structuredContent"]["error"]["code"],
            serde_json::Value::from("NOT_FOUND")
        );
    }

    #[test]
    fn missing_descriptor_is_core_unavailable() {
        let path = std::env::temp_dir().join("mcp-bridge-missing.json");
        let _ = std::fs::remove_file(&path);
        let mut output = Vec::new();
        let err = run_session(EmptyRegistry, &[][..], &mut output, &path)
            .expect_err("missing descriptor fails");
        assert_eq!(err.code, mcp_server::BridgeCode::CoreUnavailable);
    }

    #[test]
    fn version_mismatch_fails_before_session() {
        let dir = std::env::temp_dir();
        let path = write_descriptor(&dir, "mcp-bridge-mismatch.json", "2024-01-01");
        let mut output = Vec::new();
        let err =
            run_session(EmptyRegistry, &[][..], &mut output, &path).expect_err("mismatch fails");
        assert_eq!(err.code, mcp_server::BridgeCode::ProtocolVersionMismatch);
        let _ = std::fs::remove_file(&path);
    }
}
