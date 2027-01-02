//! IPC 错误信封契约（docs/17 §3.2、§3.3）。
//!
//! 校验：错误统一信封 `{ code, message, details?, trace_id }`；code 全大写
//! snake_case；docs/17 §3.3 与 docs/07 §3.5 列举的错误码均能在 shared 冻结目录
//! 中解析；文档别名与目录稳定码的映射如实记录，不新增错误码、不改业务代码。

use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

fn is_upper_snake_case(code: &str) -> bool {
    !code.is_empty()
        && code
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
        && !code.starts_with('_')
        && !code.ends_with('_')
        && !code.contains("__")
}

/// docs/17 §3.3 分组列举、必须在 shared 冻结目录中存在的稳定码。
const DOC_17_CODES: &[&str] = &[
    "VALIDATION_FAILED",
    "NOT_FOUND",
    "CONFLICT",
    "PRECONDITION_FAILED",
    "INTERNAL_ERROR",
    "DB_BUSY",
    "DB_CORRUPT",
    "VERSION_CONFLICT",
    "OPTIMISTIC_LOCK_FAILED",
    "PERMISSION_DENIED",
    "UNAUTHORIZED",
    "APPROVAL_REQUIRED",
    "APPROVAL_EXPIRED",
    "TOOL_DISABLED",
    "CREDENTIAL_NOT_CONFIGURED",
    "AI_PROVIDER_ERROR",
    "PROVIDER_TIMEOUT",
    "PROVIDER_RATE_LIMITED",
    "ROUTE_NOT_CONFIGURED",
    "MODEL_CAPABILITY_MISMATCH",
    "DATA_INSUFFICIENT",
    "STORAGE_OFFLINE",
    "FILE_NOT_FOUND",
    "HASH_MISMATCH",
    "PATH_NOT_ALLOWED",
    "PAYLOAD_TOO_LARGE",
    "TASK_CANCELLED",
    "JOB_NOT_RETRYABLE",
    "WORKFLOW_STATE_INVALID",
    "SETTING_INVALID",
    "BACKUP_FAILED",
    "RESTORE_FAILED",
    "MIGRATION_FAILED",
];

/// docs/07 §3.5 列举码 → shared 稳定目录码的别名映射。
///
/// 文档 `RATE_LIMITED` 对应目录 `PROVIDER_RATE_LIMITED`（§3.3 AI 与 MCP 分组
/// 同名）；其余码名与目录一致。
const DOC_07_ALIAS: &[(&str, &str)] = &[
    ("VALIDATION_FAILED", "VALIDATION_FAILED"),
    ("NOT_FOUND", "NOT_FOUND"),
    ("CONFLICT", "CONFLICT"),
    ("VERSION_CONFLICT", "VERSION_CONFLICT"),
    ("PERMISSION_DENIED", "PERMISSION_DENIED"),
    ("TOOL_DISABLED", "TOOL_DISABLED"),
    ("APPROVAL_REQUIRED", "APPROVAL_REQUIRED"),
    ("PRECONDITION_FAILED", "PRECONDITION_FAILED"),
    ("RATE_LIMITED", "PROVIDER_RATE_LIMITED"),
    ("PAYLOAD_TOO_LARGE", "PAYLOAD_TOO_LARGE"),
    ("DATA_INSUFFICIENT", "DATA_INSUFFICIENT"),
    ("STORAGE_OFFLINE", "STORAGE_OFFLINE"),
    ("INTERNAL_ERROR", "INTERNAL_ERROR"),
];

#[test]
fn catalog_codes_are_upper_snake_case() {
    for code in ErrorCode::ALL {
        assert!(
            is_upper_snake_case(code.code),
            "错误码 `{}` 不是全大写 snake_case",
            code.code
        );
    }
}

#[test]
fn docs17_listed_codes_resolve_in_catalog() {
    for expected in DOC_17_CODES {
        assert!(
            ErrorCode::by_code(expected).is_some(),
            "docs/17 §3.3 列举码 `{expected}` 未在 shared 冻结目录中定义"
        );
    }
}

#[test]
fn docs07_alias_codes_resolve_in_catalog() {
    for (doc_code, catalog_code) in DOC_07_ALIAS {
        assert!(
            ErrorCode::by_code(catalog_code).is_some(),
            "docs/07 别名 `{doc_code}` 映射目录码 `{catalog_code}` 未定义"
        );
    }
}

#[test]
fn error_envelope_serializes_contract_fields() {
    let trace = TraceId::generate();
    let err = AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone());

    let value = serde_json::to_value(&err).expect("serialize AppError");
    let obj = value.as_object().expect("error envelope is object");

    assert_eq!(obj["code"], "VALIDATION_FAILED");
    assert!(obj["message"].is_string() && !obj["message"].as_str().unwrap().is_empty());
    assert!(obj["trace_id"].is_string());
    assert_eq!(obj["trace_id"].as_str().unwrap(), trace.as_str());
    // 无 details 时字段省略，不序列化为 null。
    assert!(!obj.contains_key("details"));
}

#[test]
fn error_envelope_carries_details_when_present() {
    let trace = TraceId::generate();
    let details = serde_json::json!({ "field": "page", "page": 0 });
    let err = AppError::new(
        ErrorCode::VALIDATION_FAILED,
        "page 必须 ≥ 1",
        Some(details.clone()),
        trace,
    );

    let value = serde_json::to_value(&err).expect("serialize AppError");
    let obj = value.as_object().expect("error envelope is object");
    assert_eq!(obj["details"], details);
}
