//! Credential adapter error type (docs/06 §13.1 AdapterError; docs/16 §4).
//!
//! 安全口径：错误只携带归一化错误码与静态原因；`Debug`/`Display` 手工实现，
//! 保证不出现凭据明文，也不携带完整的 secure_storage_ref（docs/16 §4.1）。
//! 本错误类型是适配器内部错误；映射为冻结 `AppError` 错误码的动作发生在
//! 组合根/应用层，不在本卡新增错误码。

use std::fmt;

/// Credential adapter error. Never contains secret material or a full
/// credential reference (enforced by typed fields + redaction tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialError {
    /// 凭据后端不可用（如 OS keyring 缺失/未链接）；`reason` 为静态描述，不含密钥。
    Unavailable {
        /// Static, secret-free explanation of why the backend is unavailable.
        reason: String,
    },
    /// 引用的凭据条目不存在。
    NotFound,
    /// 凭据引用不合法（空值或包含控制字符）。
    InvalidReference,
    /// 后端返回的归一化错误码（如 keyring 平台错误类别），不含明文。
    Backend {
        /// Normalized backend error category; never a secret or raw OS message.
        code: String,
    },
}

impl CredentialError {
    /// 归一化错误码（供日志/审计记录；适配器内部码，不进入冻结 AppError 全集）。
    pub fn code(&self) -> &'static str {
        match self {
            CredentialError::Unavailable { .. } => "CREDENTIAL_STORE_UNAVAILABLE",
            CredentialError::NotFound => "CREDENTIAL_NOT_FOUND",
            CredentialError::InvalidReference => "CREDENTIAL_REFERENCE_INVALID",
            CredentialError::Backend { .. } => "CREDENTIAL_BACKEND_ERROR",
        }
    }
}

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CredentialError::Unavailable { reason } => {
                write!(f, "credential store unavailable ({reason})")
            }
            CredentialError::NotFound => write!(f, "credential entry not found"),
            CredentialError::InvalidReference => write!(f, "credential reference invalid"),
            CredentialError::Backend { code } => write!(f, "credential backend error ({code})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::{CredentialReference, SecretValue};

    const SECRET: &str = "sk-test-1234567890abcdef-SECRET";

    fn all_errors() -> Vec<CredentialError> {
        vec![
            CredentialError::Unavailable {
                reason: "os keyring missing".to_owned(),
            },
            CredentialError::NotFound,
            CredentialError::InvalidReference,
            CredentialError::Backend {
                code: "platform_error".to_owned(),
            },
        ]
    }

    #[test]
    fn error_display_and_debug_never_contain_secret() {
        for error in all_errors() {
            let rendered = format!("{error} | {error:?}");
            assert!(!rendered.contains(SECRET), "secret leaked: {rendered}");
        }
    }

    #[test]
    fn error_codes_are_normalized_and_stable() {
        assert_eq!(all_errors()[0].code(), "CREDENTIAL_STORE_UNAVAILABLE");
        assert_eq!(all_errors()[1].code(), "CREDENTIAL_NOT_FOUND");
        assert_eq!(all_errors()[2].code(), "CREDENTIAL_REFERENCE_INVALID");
        assert_eq!(all_errors()[3].code(), "CREDENTIAL_BACKEND_ERROR");
    }

    /// 引用掩码：完整值不进日志；Debug/Display 均为掩码形式（docs/16 §4.1）。
    #[test]
    fn reference_display_is_masked() {
        let reference =
            CredentialReference::new("creator-os/ai/openai/main-key").expect("valid reference");
        let rendered = format!("{reference} | {reference:?}");
        assert!(!rendered.contains("creator-os/ai/openai/main-key"));
        assert!(rendered.contains("***"));
    }

    /// SecretValue 的 Debug/Display 永不暴露明文（docs/16 §4.1/§4.2）。
    #[test]
    fn secret_value_debug_and_display_are_redacted() {
        let secret = SecretValue::from_string(SECRET);
        let rendered = format!("{secret:?} | {secret} | {:?}", vec![&secret]);
        assert!(!rendered.contains(SECRET), "secret leaked: {rendered}");
        assert!(rendered.contains("REDACTED"));
    }
}

/// 日志脱敏检索断言（docs/16 §4.2、docs/06 §13.2）：即便错误行被拼进日志文本，
/// 经 shared 脱敏过滤器后明文密钥必须被掩码。
#[cfg(test)]
mod redaction_tests {
    use crate::error::CredentialError;
    use crate::port::CredentialReference;

    const SECRET: &str = "sk-test-1234567890abcdef-SECRET";

    #[test]
    fn log_line_with_secret_is_masked_by_shared_redactor() {
        let reference = CredentialReference::new("creator-os/ai/openai/main-key").unwrap();
        let error = CredentialError::NotFound;
        let raw_log_line = format!(
            "credential op failed: {error} ref={} secret={SECRET}",
            reference.as_str()
        );
        let redacted = shared::redact::redact_str(&raw_log_line);
        assert!(
            !redacted.contains(SECRET),
            "redaction missed secret: {redacted}"
        );

        // 本适配器自身的日志口径：只输出归一化错误与掩码引用，
        // 明文密钥与完整 secure_storage_ref 均不出现（docs/16 §4.1/§4.2）。
        let normalized_log_line =
            format!("credential op failed: {error} ref={}", reference.masked());
        assert!(!normalized_log_line.contains(SECRET));
        assert!(!normalized_log_line.contains(reference.as_str()));
    }
}
