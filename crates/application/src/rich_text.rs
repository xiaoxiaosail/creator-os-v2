//! 富文本文档 JSON 的服务端校验与纯文本派生（W0 冻结 F2/F4/F6）。
//!
//! 入库口径：编辑器产出规范化文档 JSON（`schema_version` + `type: "doc"` + 白名单节点），
//! HTML 不作入库格式；后端在入库前再次校验 / 清洗，不接受未清洗 HTML 或危险 URL；
//! 纯文本由后端从文档 JSON 派生并入库存准，前端仅作临时展示。
//!
//! 本模块不引入第三方 HTML 解析库；按冻结 P0 节点 / 标记白名单做结构校验与危险串扫描。

use serde_json::Value;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

/// 文档 JSON 结构版本（F2：含 `schema_version`；升级有兼容处理）。
pub const DOC_SCHEMA_VERSION: i64 = 1;

/// P0 块级 / 行内节点白名单（F3；超白名单格式走 W0 变更，不静默放开）。
const NODE_TYPES: &[&str] = &[
    "doc",
    "paragraph",
    "heading",
    "bulletList",
    "orderedList",
    "listItem",
    "hardBreak",
    "text",
    "evidenceRef",
];

/// P0 行内标记白名单（F3）。
const MARK_TYPES: &[&str] = &["bold", "italic", "underline", "strike", "link"];

/// 允许的链接协议（其他 scheme 一律拒绝，防 `javascript:` / `data:` 注入）。
const LINK_ALLOWED_SCHEMES: &[&str] = &["http://", "https://", "mailto:", "#"];

/// 危险标记 / 脚本片段（大小写不敏感子串扫描；出现即拒绝）。
const DANGEROUS_MARKUPS: &[&str] = &[
    "<script", "</script", "<iframe", "<object", "<embed", "<style", "<link", "<meta", "<body",
    "<img", "<svg", "<frame", "<applet",
];

/// 危险 URL scheme（大小写不敏感子串扫描）。
const DANGEROUS_SCHEMES: &[&str] = &["javascript:", "data:", "vbscript:", "file:"];

/// 校验一份规范化文档 JSON；返回解析后的结构化值。
///
/// 空字符串视为空文档（返回 `None` 由调用方落库空文档）；非空输入必须通过
/// 结构白名单、危险串与链接协议校验，否则返回 `VALIDATION_FAILED`。
pub fn validate_document(raw: &str, trace: &TraceId) -> Result<Option<Value>, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let value: Value = serde_json::from_str(trimmed)
        .map_err(|_| validation_failed("content", "文档 JSON 不合法", trace))?;

    let Some(object) = value.as_object() else {
        return Err(validation_failed("content", "文档必须为 JSON 对象", trace));
    };

    let schema_version = object
        .get("schema_version")
        .and_then(Value::as_i64)
        .ok_or_else(|| validation_failed("content", "缺少 schema_version", trace))?;
    if schema_version != DOC_SCHEMA_VERSION {
        return Err(validation_failed(
            "content",
            &format!("schema_version 仅支持 {DOC_SCHEMA_VERSION}"),
            trace,
        ));
    }

    let doc_type = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| validation_failed("content", "缺少 type 字段", trace))?;
    if doc_type != "doc" {
        return Err(validation_failed("content", "顶层 type 必须为 doc", trace));
    }

    validate_node(&value, trace)?;
    Ok(Some(value))
}

/// 递归校验单个节点 / 标记。
fn validate_node(node: &Value, trace: &TraceId) -> Result<(), AppError> {
    let object = node
        .as_object()
        .ok_or_else(|| validation_failed("content", "节点必须为 JSON 对象", trace))?;

    let node_type = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| validation_failed("content", "节点缺少 type", trace))?;
    if !NODE_TYPES.contains(&node_type) {
        return Err(validation_failed(
            "content",
            &format!("节点类型 {node_type} 不在白名单"),
            trace,
        ));
    }

    // 标记数组校验。
    if let Some(marks) = object.get("marks").and_then(Value::as_array) {
        for mark in marks {
            let mark_type = mark
                .get("type")
                .and_then(Value::as_str)
                .ok_or_else(|| validation_failed("content", "标记缺少 type", trace))?;
            if !MARK_TYPES.contains(&mark_type) {
                return Err(validation_failed(
                    "content",
                    &format!("标记类型 {mark_type} 不在白名单"),
                    trace,
                ));
            }
            if mark_type == "link" {
                validate_link_href(mark, trace)?;
            }
        }
    }

    // 属性对象键 / 值扫描：拒绝事件属性键与危险串。
    if let Some(attrs) = object.get("attrs").and_then(Value::as_object) {
        for (key, attr_value) in attrs {
            if key.starts_with("on") {
                return Err(validation_failed("content", "事件属性键不允许", trace));
            }
            scan_dangerous(attr_value, trace)?;
        }
    }

    // 文本节点文本与子节点递归。
    if let Some(text) = object.get("text").and_then(Value::as_str) {
        scan_dangerous(&Value::String(text.to_owned()), trace)?;
    }
    if let Some(children) = object.get("content").and_then(Value::as_array) {
        for child in children {
            validate_node(child, trace)?;
        }
    }

    Ok(())
}

/// 校验链接标记 href 协议。
fn validate_link_href(mark: &Value, trace: &TraceId) -> Result<(), AppError> {
    let href = mark
        .get("attrs")
        .and_then(|attrs| attrs.get("href"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let lower = href.to_lowercase();
    let allowed = LINK_ALLOWED_SCHEMES
        .iter()
        .any(|scheme| lower.starts_with(scheme));
    if !allowed {
        return Err(validation_failed("content", "链接协议不被允许", trace));
    }
    Ok(())
}

/// 扫描任意 JSON 值中的危险标记 / 脚本片段与危险 URL。
fn scan_dangerous(value: &Value, trace: &TraceId) -> Result<(), AppError> {
    match value {
        Value::String(text) => {
            let lower = text.to_lowercase();
            if DANGEROUS_MARKUPS
                .iter()
                .any(|markup| lower.contains(markup))
            {
                return Err(validation_failed(
                    "content",
                    "包含未清洗的 HTML 片段",
                    trace,
                ));
            }
            if DANGEROUS_SCHEMES
                .iter()
                .any(|scheme| lower.contains(scheme))
            {
                return Err(validation_failed("content", "包含危险 URL 协议", trace));
            }
            if has_event_handler(&lower) {
                return Err(validation_failed("content", "包含事件处理属性", trace));
            }
        }
        Value::Array(items) => {
            for item in items {
                scan_dangerous(item, trace)?;
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                scan_dangerous(item, trace)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// 粗扫 `on\w+=` 事件处理属性（无正则 crate：按字母数字边界判定）。
fn has_event_handler(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'o' && bytes[i + 1] == b'n' {
            let mut j = i + 2;
            let mut has_alnum = false;
            while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                has_alnum = true;
                j += 1;
            }
            if has_alnum && j < bytes.len() && bytes[j] == b'=' {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// 从规范化文档 JSON 派生纯文本（F4：字数统计与纯文本 diff 口径）。
///
/// 块级节点子节点之间以换行分隔；空文档返回空字符串。
pub fn derive_plain_text(doc: Option<&Value>) -> String {
    let Some(doc) = doc else {
        return String::new();
    };
    let mut out = String::new();
    collect_text(doc, &mut out, true);
    out
}

/// 递归收集文本节点；块级兄弟之间补换行。
fn collect_text(node: &Value, out: &mut String, is_root: bool) {
    let Some(object) = node.as_object() else {
        return;
    };
    let node_type = object
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if node_type == "text" {
        if let Some(text) = object.get("text").and_then(Value::as_str) {
            out.push_str(text);
        }
    }

    if let Some(children) = object.get("content").and_then(Value::as_array) {
        for (index, child) in children.iter().enumerate() {
            if !is_root && index > 0 && is_block(child) {
                out.push('\n');
            }
            collect_text(child, out, false);
        }
    }
}

/// 判断节点是否为块级节点（用于纯文本换行分隔）。
fn is_block(node: &Value) -> bool {
    matches!(
        node.get("type").and_then(Value::as_str),
        Some("paragraph")
            | Some("heading")
            | Some("bulletList")
            | Some("orderedList")
            | Some("listItem")
    )
}

fn validation_failed(field: &str, reason: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        reason,
        Some(serde_json::json!({ "field": field })),
        trace.clone(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace() -> TraceId {
        TraceId::generate()
    }

    #[test]
    fn accepts_empty_document() {
        let doc = validate_document("", &trace()).expect("empty ok");
        assert!(doc.is_none());
        assert_eq!(derive_plain_text(doc.as_ref()), "");
    }

    #[test]
    fn accepts_whitelisted_paragraph_document() {
        let raw = r#"{
            "schema_version": 1,
            "type": "doc",
            "content": [
                {
                    "type": "paragraph",
                    "content": [
                        { "type": "text", "text": "第一段" },
                        {
                            "type": "text",
                            "marks": [{ "type": "bold" }],
                            "text": "加粗"
                        }
                    ]
                },
                {
                    "type": "heading",
                    "attrs": { "level": 2 },
                    "content": [{ "type": "text", "text": "标题" }]
                }
            ]
        }"#;
        let doc = validate_document(raw, &trace()).expect("valid doc");
        let plain = derive_plain_text(doc.as_ref());
        assert!(plain.contains("第一段"));
        assert!(plain.contains("标题"));
    }

    #[test]
    fn rejects_script_markup_in_text() {
        let raw = r#"{
            "schema_version": 1,
            "type": "doc",
            "content": [{ "type": "text", "text": "<script>alert(1)</script>" }]
        }"#;
        let err = validate_document(raw, &trace()).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }

    #[test]
    fn rejects_javascript_href() {
        let raw = r#"{
            "schema_version": 1,
            "type": "doc",
            "content": [{
                "type": "text",
                "marks": [{ "type": "link", "attrs": { "href": "javascript:alert(1)" } }],
                "text": "x"
            }]
        }"#;
        let err = validate_document(raw, &trace()).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }

    #[test]
    fn rejects_unknown_node_type() {
        let raw = r#"{
            "schema_version": 1,
            "type": "doc",
            "content": [{ "type": "codeBlock", "content": [] }]
        }"#;
        let err = validate_document(raw, &trace()).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }

    #[test]
    fn rejects_event_handler_attr_key() {
        let raw = r#"{
            "schema_version": 1,
            "type": "doc",
            "content": [{
                "type": "paragraph",
                "attrs": { "onclick": "alert(1)" },
                "content": []
            }]
        }"#;
        let err = validate_document(raw, &trace()).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }
}
