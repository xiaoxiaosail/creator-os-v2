//! Unified `AppError` envelope and the frozen error-code catalog.
//!
//! Envelope shape (docs/06 §13.1, docs/17 §3.2): `{ code, message, details?, trace_id }`.
//! The catalog is the union of docs/06 §13.1 and docs/17 §3.3; every entry records its
//! layer (DomainError / AppError / AdapterError) and whether it is retryable.
//!
//! `message` is a safe, user-facing Chinese description; SQL fragments, file paths,
//! stacks and credentials must never reach this envelope (docs/16 §3.2, docs/17 §8.2).

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::trace::TraceId;

/// Layer that produced the error (docs/06 §13.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ErrorLayer {
    /// DomainError: business rule / state violations raised inside the domain layer.
    Domain,
    /// AppError: application-level validation, permission or use-case failures.
    Application,
    /// AdapterError: infrastructure / external provider failures, classified retryable or not.
    Adapter,
}

/// Retryability classification for AdapterError (docs/06 §13.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Retryable {
    Yes,
    No,
}

/// Frozen metadata for a single error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorCode {
    /// Stable `UPPER_SNAKE_CASE` code exposed to the frontend.
    pub code: &'static str,
    pub layer: ErrorLayer,
    pub retryable: Retryable,
    /// Default safe user-facing message when the caller does not supply one.
    pub default_message: &'static str,
}

impl ErrorCode {
    // ---- DomainError (docs/06 §13.1) ----
    pub const PROJECT_NOT_FOUND: Self = Self {
        code: "PROJECT_NOT_FOUND",
        layer: ErrorLayer::Domain,
        retryable: Retryable::No,
        default_message: "项目不存在",
    };
    pub const VERSION_CONFLICT: Self = Self {
        code: "VERSION_CONFLICT",
        layer: ErrorLayer::Domain,
        retryable: Retryable::No,
        default_message: "当前版本已变化，请刷新后重试",
    };
    pub const INVALID_STATE: Self = Self {
        code: "INVALID_STATE",
        layer: ErrorLayer::Domain,
        retryable: Retryable::No,
        default_message: "当前状态不允许该操作",
    };
    pub const APPROVAL_REQUIRED: Self = Self {
        code: "APPROVAL_REQUIRED",
        layer: ErrorLayer::Domain,
        retryable: Retryable::No,
        default_message: "需要审批后执行",
    };
    pub const APPROVAL_EXPIRED: Self = Self {
        code: "APPROVAL_EXPIRED",
        layer: ErrorLayer::Domain,
        retryable: Retryable::No,
        default_message: "审批已过期，请重新提交",
    };
    pub const WORKFLOW_STATE_INVALID: Self = Self {
        code: "WORKFLOW_STATE_INVALID",
        layer: ErrorLayer::Domain,
        retryable: Retryable::No,
        default_message: "工作流状态不合法",
    };

    // ---- AppError (docs/06 §13.1) ----
    pub const VALIDATION_FAILED: Self = Self {
        code: "VALIDATION_FAILED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "输入参数校验失败",
    };
    pub const PERMISSION_DENIED: Self = Self {
        code: "PERMISSION_DENIED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "无权执行该操作",
    };
    pub const NOT_FOUND: Self = Self {
        code: "NOT_FOUND",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "记录不存在",
    };
    pub const CONFLICT: Self = Self {
        code: "CONFLICT",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "资源冲突，请刷新后重试",
    };
    pub const STORAGE_OFFLINE: Self = Self {
        code: "STORAGE_OFFLINE",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "存储不可用",
    };
    pub const AI_PROVIDER_ERROR: Self = Self {
        code: "AI_PROVIDER_ERROR",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "AI 服务商调用失败",
    };
    pub const PRECONDITION_FAILED: Self = Self {
        code: "PRECONDITION_FAILED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "前置条件不满足",
    };
    pub const INTERNAL_ERROR: Self = Self {
        code: "INTERNAL_ERROR",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "内部错误",
    };
    pub const UNAUTHORIZED: Self = Self {
        code: "UNAUTHORIZED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "未授权",
    };
    pub const TOOL_DISABLED: Self = Self {
        code: "TOOL_DISABLED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "工具已禁用",
    };
    pub const ROUTE_NOT_CONFIGURED: Self = Self {
        code: "ROUTE_NOT_CONFIGURED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "未配置可用路由",
    };
    pub const MODEL_CAPABILITY_MISMATCH: Self = Self {
        code: "MODEL_CAPABILITY_MISMATCH",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "模型能力不匹配",
    };
    pub const DATA_INSUFFICIENT: Self = Self {
        code: "DATA_INSUFFICIENT",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "数据不足",
    };
    pub const PATH_NOT_ALLOWED: Self = Self {
        code: "PATH_NOT_ALLOWED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "路径不允许访问",
    };
    pub const PAYLOAD_TOO_LARGE: Self = Self {
        code: "PAYLOAD_TOO_LARGE",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "载荷过大",
    };
    pub const TASK_CANCELLED: Self = Self {
        code: "TASK_CANCELLED",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "任务已取消",
    };
    pub const JOB_NOT_RETRYABLE: Self = Self {
        code: "JOB_NOT_RETRYABLE",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "任务不可重试",
    };
    pub const SETTING_INVALID: Self = Self {
        code: "SETTING_INVALID",
        layer: ErrorLayer::Application,
        retryable: Retryable::No,
        default_message: "设置项不合法",
    };

    // ---- AdapterError (docs/06 §13.1) ----
    pub const DB_BUSY: Self = Self {
        code: "DB_BUSY",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::Yes,
        default_message: "数据库繁忙，请稍后重试",
    };
    pub const DB_CORRUPT: Self = Self {
        code: "DB_CORRUPT",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "数据库损坏",
    };
    pub const PROVIDER_TIMEOUT: Self = Self {
        code: "PROVIDER_TIMEOUT",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::Yes,
        default_message: "服务商响应超时",
    };
    pub const PROVIDER_RATE_LIMITED: Self = Self {
        code: "PROVIDER_RATE_LIMITED",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::Yes,
        default_message: "服务商限流，请稍后重试",
    };
    pub const CREDENTIAL_NOT_CONFIGURED: Self = Self {
        code: "CREDENTIAL_NOT_CONFIGURED",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "凭据未配置",
    };
    pub const OPTIMISTIC_LOCK_FAILED: Self = Self {
        code: "OPTIMISTIC_LOCK_FAILED",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "并发修改冲突，请刷新后重试",
    };
    pub const FILE_NOT_FOUND: Self = Self {
        code: "FILE_NOT_FOUND",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "文件不存在",
    };
    pub const HASH_MISMATCH: Self = Self {
        code: "HASH_MISMATCH",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "哈希校验不一致",
    };
    pub const BACKUP_FAILED: Self = Self {
        code: "BACKUP_FAILED",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "备份失败",
    };
    pub const RESTORE_FAILED: Self = Self {
        code: "RESTORE_FAILED",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "恢复失败",
    };
    pub const MIGRATION_FAILED: Self = Self {
        code: "MIGRATION_FAILED",
        layer: ErrorLayer::Adapter,
        retryable: Retryable::No,
        default_message: "数据库迁移失败",
    };

    /// Frozen catalog: union of docs/06 §13.1 and docs/17 §3.3, no duplicates.
    pub const ALL: &[Self] = &[
        Self::PROJECT_NOT_FOUND,
        Self::VERSION_CONFLICT,
        Self::INVALID_STATE,
        Self::APPROVAL_REQUIRED,
        Self::APPROVAL_EXPIRED,
        Self::WORKFLOW_STATE_INVALID,
        Self::VALIDATION_FAILED,
        Self::PERMISSION_DENIED,
        Self::NOT_FOUND,
        Self::CONFLICT,
        Self::STORAGE_OFFLINE,
        Self::AI_PROVIDER_ERROR,
        Self::PRECONDITION_FAILED,
        Self::INTERNAL_ERROR,
        Self::UNAUTHORIZED,
        Self::TOOL_DISABLED,
        Self::ROUTE_NOT_CONFIGURED,
        Self::MODEL_CAPABILITY_MISMATCH,
        Self::DATA_INSUFFICIENT,
        Self::PATH_NOT_ALLOWED,
        Self::PAYLOAD_TOO_LARGE,
        Self::TASK_CANCELLED,
        Self::JOB_NOT_RETRYABLE,
        Self::SETTING_INVALID,
        Self::DB_BUSY,
        Self::DB_CORRUPT,
        Self::PROVIDER_TIMEOUT,
        Self::PROVIDER_RATE_LIMITED,
        Self::CREDENTIAL_NOT_CONFIGURED,
        Self::OPTIMISTIC_LOCK_FAILED,
        Self::FILE_NOT_FOUND,
        Self::HASH_MISMATCH,
        Self::BACKUP_FAILED,
        Self::RESTORE_FAILED,
        Self::MIGRATION_FAILED,
    ];

    /// Looks up metadata by stable code string.
    pub fn by_code(code: &str) -> Option<&'static Self> {
        Self::ALL.iter().find(|entry| entry.code == code)
    }

    /// Whether the operation may be retried (AdapterError classification).
    pub fn is_retryable(&self) -> bool {
        matches!(self.retryable, Retryable::Yes)
    }
}

/// Unified error envelope returned over IPC / MCP (docs/17 §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppError {
    /// Stable `UPPER_SNAKE_CASE` error code from [`ErrorCode::ALL`].
    pub code: String,
    /// Safe, user-facing Chinese description; no SQL, paths, stacks or credentials.
    pub message: String,
    /// Optional structured supplement; fields are per-code and must hold no secrets.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Unknown)]
    pub details: Option<serde_json::Value>,
    /// Server-generated correlation ID propagated through the command call chain.
    pub trace_id: String,
}

impl AppError {
    /// Builds an error from a frozen code, explicit message and optional details.
    pub fn new(
        code: ErrorCode,
        message: impl Into<String>,
        details: Option<serde_json::Value>,
        trace_id: TraceId,
    ) -> Self {
        Self {
            code: code.code.to_string(),
            message: message.into(),
            details,
            trace_id: trace_id.into_string(),
        }
    }

    /// Builds an error using the code's default safe message.
    pub fn from_code(code: ErrorCode, trace_id: TraceId) -> Self {
        Self::new(code, code.default_message, None, trace_id)
    }

    /// Looks up the metadata for this error's code, if it belongs to the catalog.
    pub fn metadata(&self) -> Option<&'static ErrorCode> {
        ErrorCode::by_code(&self.code)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_codes_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for entry in ErrorCode::ALL {
            assert!(
                seen.insert(entry.code),
                "duplicate error code: {}",
                entry.code
            );
        }
    }

    #[test]
    fn catalog_codes_are_upper_snake_case() {
        for entry in ErrorCode::ALL {
            assert!(
                entry
                    .code
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
                "code {} is not UPPER_SNAKE_CASE",
                entry.code
            );
            assert!(entry.code.chars().next().unwrap().is_ascii_uppercase());
        }
    }

    #[test]
    fn by_code_roundtrip() {
        for entry in ErrorCode::ALL {
            let found = ErrorCode::by_code(entry.code).expect("code must resolve");
            assert_eq!(found.code, entry.code);
            assert_eq!(found.layer, entry.layer);
            assert_eq!(found.retryable, entry.retryable);
        }
        assert!(ErrorCode::by_code("NOT_IN_CATALOG").is_none());
    }

    #[test]
    fn envelope_serializes_with_optional_details_omitted() {
        let trace = TraceId::generate();
        let err = AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone());
        let value = serde_json::to_value(&err).expect("serialize");
        assert_eq!(value["code"], "VALIDATION_FAILED");
        assert!(value["details"].is_null());
        assert_eq!(value["trace_id"], serde_json::Value::from(trace.as_str()));

        let restored: AppError = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored.code, err.code);
        assert_eq!(restored.message, err.message);
        assert_eq!(restored.trace_id, err.trace_id);
    }

    #[test]
    fn envelope_keeps_details_when_present() {
        let details = serde_json::json!({ "field": "based_on_version_id" });
        let err = AppError::new(
            ErrorCode::VERSION_CONFLICT,
            "版本冲突",
            Some(details.clone()),
            TraceId::generate(),
        );
        let value = serde_json::to_value(&err).expect("serialize");
        assert_eq!(value["details"], details);
        let restored: AppError = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored.details, Some(details));
    }
}
