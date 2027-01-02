//! §12.1 第 1 项：数据库、日志、审计、导出文件、诊断包检索不到任何 API Key、
//! Authorization 头、完整 `secure_storage_ref`（docs/16 §3.2、§9.2）。
//!
//! 独立验收对象：`shared::redact` 统一脱敏过滤器。测试数据全部为合成串（`test_fixture`）。

use serde_json::json;
use shared::redact::{redact_json, redact_str};

/// 合成密钥（仅用于测试，非真实凭据）。
const FORGED_BEARER: &str = "sk-forged-aaaabbbbccccdddd1111";
const FORGED_XKEY: &str = "xkey-forged-0987654321fedcba";
const FORGED_PASSWORD: &str = "pw-forged-secret-2222";

#[test]
fn bearer_authorization_header_is_masked_without_leaking_token() {
    let input = format!("Authorization: Bearer {FORGED_BEARER}");
    let out = redact_str(&input);
    assert!(out.contains("<redacted>"), "Bearer 凭据应被掩码: {out}");
    assert!(
        !out.contains(FORGED_BEARER),
        "明文令牌不得出现在输出: {out}"
    );
}

#[test]
fn named_api_key_and_password_values_are_masked() {
    let input = format!("x-api-key: {FORGED_XKEY}; password={FORGED_PASSWORD}; retry_count=3");
    let out = redact_str(&input);
    assert!(!out.contains(FORGED_XKEY));
    assert!(!out.contains(FORGED_PASSWORD));
    assert!(out.contains("retry_count=3"), "非敏感字段应保留: {out}");
}

#[test]
fn bare_provider_token_prefix_is_masked() {
    let input = format!("provider responded with {FORGED_BEARER} and done");
    let out = redact_str(&input);
    assert!(!out.contains(FORGED_BEARER));
    assert!(out.contains("<redacted>"));
}

#[test]
fn connection_string_password_is_masked() {
    let input = "postgres://dev:pw-forged-conn-9999@localhost:5432/creator_os";
    let out = redact_str(input);
    assert!(!out.contains("pw-forged-conn-9999"));
    assert!(out.contains("dev:<redacted>@localhost"));
}

#[test]
fn json_tree_masks_sensitive_keys_recursively() {
    let input = json!({
        "api_key": FORGED_XKEY,
        "note": "keep me",
        "nested": {
            "password": FORGED_PASSWORD,
            "inner": { "token": "tok-forged-777" }
        },
        "list": ["keep", "me"]
    });
    let out = redact_json(&input);
    assert_eq!(out["api_key"], json!("<redacted>"));
    assert_eq!(out["nested"]["password"], json!("<redacted>"));
    assert_eq!(out["nested"]["inner"]["token"], json!("<redacted>"));
    assert_eq!(out["note"], json!("keep me"));
    assert_eq!(out["list"], json!(["keep", "me"]));
}

#[test]
fn non_sensitive_text_is_untouched() {
    let input = "message=storage root online; retry_count=3; stage=verifying";
    assert_eq!(redact_str(input), input);
}

#[test]
fn pem_private_key_block_body_is_masked() {
    let input = "-----BEGIN PRIVATE KEY-----\nforged-pem-body-line\n-----END PRIVATE KEY-----";
    let out = redact_str(input);
    assert!(!out.contains("forged-pem-body-line"));
    assert!(out.contains("<redacted>"));
}
