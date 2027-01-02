//! MCP 报文夹具信封契约（docs/07 §3.4）。
//!
//! 校验 `fixtures/mcp_mock/` 下合成样例符合成功 / 失败统一封装形状；夹具本身只作
//! 契约样例，不连接真实 MCP 服务或收费 API。

use serde_json::Value;

const SUCCESS: &str = include_str!("../../../fixtures/mcp_mock/envelope_success.json");
const ERROR: &str = include_str!("../../../fixtures/mcp_mock/envelope_error.json");

#[test]
fn success_envelope_matches_contract() {
    let value: Value = serde_json::from_str(SUCCESS).expect("parse success fixture");
    let obj = value.as_object().expect("success envelope is object");

    assert_eq!(obj["schema_version"], "1.1");
    assert_eq!(obj["ok"], true);
    assert!(obj["data"].is_object());

    let meta = obj["meta"].as_object().expect("meta object");
    assert!(meta["request_id"].is_string());
    assert!(meta["correlation_id"].is_string());
}

#[test]
fn error_envelope_matches_contract() {
    let value: Value = serde_json::from_str(ERROR).expect("parse error fixture");
    let obj = value.as_object().expect("error envelope is object");

    assert_eq!(obj["schema_version"], "1.1");
    assert_eq!(obj["ok"], false);

    let error = obj["error"].as_object().expect("error object");
    assert!(error["code"].is_string());
    assert!(error["message"].is_string());
    assert!(error["details"].is_object());
    assert!(error["trace_id"].is_string());
}
