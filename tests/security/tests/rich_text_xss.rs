//! §12.1 第 8 项（后端侧）：模型产出的脚本 / HTML 不在主窗口执行；富文本只允许白名单
//! 节点与安全链接（docs/16 §6、§5；docs/05 §6.5）。
//!
//! CSP、生产调试工具禁用等前端打包侧验收项见报告跟踪项，不在本用例覆盖范围。

use application::rich_text::{derive_plain_text, validate_document};
use shared::error::ErrorCode;
use shared::trace::TraceId;

fn trace() -> TraceId {
    TraceId::generate()
}

fn doc_with_content(content: &str) -> String {
    format!(r#"{{ "schema_version": 1, "type": "doc", "content": [{content}] }}"#)
}

#[test]
fn safe_document_is_accepted_and_plain_text_derived() {
    let raw = doc_with_content(
        r#"{ "type": "paragraph", "content": [
            { "type": "text", "text": "第一段" },
            { "type": "text", "marks": [{ "type": "bold" }], "text": "加粗" }
        ] }"#,
    );
    let doc = validate_document(&raw, &trace()).expect("safe document should validate");
    let plain = derive_plain_text(doc.as_ref());
    assert!(plain.contains("第一段"));
    assert!(plain.contains("加粗"));
}

#[test]
fn script_and_iframe_markup_in_text_are_rejected() {
    for markup in ["<script>alert(1)</script>", "<iframe src=\"x\"></iframe>"] {
        let raw = doc_with_content(&format!(r#"{{ "type": "text", "text": {markup:?} }}"#));
        let err = validate_document(&raw, &trace()).expect_err("dangerous markup must be rejected");
        assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
    }
}

#[test]
fn dangerous_link_schemes_are_rejected() {
    for href in [
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "file:///etc/passwd",
    ] {
        let raw = doc_with_content(&format!(
            r#"{{ "type": "text", "marks": [{{ "type": "link", "attrs": {{ "href": {href:?} }} }}], "text": "x" }}"#
        ));
        let err = validate_document(&raw, &trace()).expect_err("dangerous href must be rejected");
        assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
    }
}

#[test]
fn event_handler_attribute_key_is_rejected() {
    let raw = doc_with_content(
        r#"{ "type": "paragraph", "attrs": { "onclick": "alert(1)" }, "content": [] }"#,
    );
    let err = validate_document(&raw, &trace()).expect_err("event handler attr must be rejected");
    assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
}

#[test]
fn unknown_node_type_is_rejected() {
    let raw = doc_with_content(r#"{ "type": "codeBlock", "content": [] }"#);
    let err = validate_document(&raw, &trace()).expect_err("unknown node type must be rejected");
    assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
}

#[test]
fn safe_link_schemes_are_accepted() {
    for href in [
        "https://example.com",
        "http://example.com",
        "mailto:a@example.com",
        "#section",
    ] {
        let raw = doc_with_content(&format!(
            r#"{{ "type": "text", "marks": [{{ "type": "link", "attrs": {{ "href": {href:?} }} }}], "text": "x" }}"#
        ));
        validate_document(&raw, &trace()).expect("safe href should validate");
    }
}

#[test]
fn empty_document_is_accepted_as_none() {
    let doc = validate_document("", &trace()).expect("empty ok");
    assert!(doc.is_none());
    assert_eq!(derive_plain_text(doc.as_ref()), "");
}
