//! HTTP 响应到归一化适配器错误的映射（docs/08 §5.6）。
//!
//! 只抽取脱敏后的错误码 / 短描述；不回显响应头、认证头、完整引用或密钥片段。

use domain::ai_provider::{AiProviderError, ProviderErrorCode, TransportErrorKind};

/// 从服务商错误体中抽取 `message`（兼容 OpenAI 与 Anthropic 形状）；失败返回通用描述。
fn extract_message(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return "服务商返回空响应".to_owned();
    }
    let value: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => return "服务商返回非 JSON 错误体".to_owned(),
    };

    let mut message: Option<String> = None;
    for pointer in ["/error/message", "/message"] {
        if let Some(text) = value.pointer(pointer).and_then(serde_json::Value::as_str) {
            message = Some(text.to_owned());
            break;
        }
    }
    if message.is_none() {
        if let Some(text) = value.get("message").and_then(serde_json::Value::as_str) {
            message = Some(text.to_owned());
        }
    }

    message
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "服务商返回错误".to_owned())
}

/// 按 HTTP 状态码与错误体归一化为 [`AiProviderError`]。
pub fn normalize_http(
    status: u16,
    body: &str,
    provider_request_id: Option<String>,
) -> AiProviderError {
    let message = extract_message(body);
    let code = match status {
        401 | 403 => ProviderErrorCode::ProviderAuthFailed,
        429 => ProviderErrorCode::ProviderRateLimited,
        400 | 422 => ProviderErrorCode::ProviderInvalidRequest,
        404 => ProviderErrorCode::ProviderModelNotFound,
        413 => ProviderErrorCode::ContextLimitExceeded,
        402 => ProviderErrorCode::QuotaExceeded,
        500..=599 => ProviderErrorCode::ProviderUnavailable,
        _ => ProviderErrorCode::ProviderUnknownError,
    };
    AiProviderError::new(code, message).with_request_id(provider_request_id)
}

/// 把传输层错误映射为超时 / 不可用归一化错误。
pub fn normalize_transport(kind: &TransportErrorKind) -> ProviderErrorCode {
    match kind {
        TransportErrorKind::Timeout => ProviderErrorCode::ProviderTimeout,
        TransportErrorKind::Connect | TransportErrorKind::Network | TransportErrorKind::Tls => {
            ProviderErrorCode::ProviderUnavailable
        }
        TransportErrorKind::Unknown => ProviderErrorCode::ProviderUnknownError,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_401_to_auth_failed() {
        let err = normalize_http(401, r#"{"error":{"message":"invalid key"}}"#, None);
        assert_eq!(err.code, ProviderErrorCode::ProviderAuthFailed);
        assert!(!err.retryable());
        assert_eq!(err.safe_message, "invalid key");
    }

    #[test]
    fn maps_429_to_retryable_rate_limited() {
        let err = normalize_http(429, r#"{"message":"rate limited"}"#, None);
        assert_eq!(err.code, ProviderErrorCode::ProviderRateLimited);
        assert!(err.retryable());
    }

    #[test]
    fn maps_5xx_to_retryable_unavailable() {
        let err = normalize_http(503, "upstream", None);
        assert_eq!(err.code, ProviderErrorCode::ProviderUnavailable);
        assert!(err.retryable());
    }

    #[test]
    fn maps_400_to_invalid_request_non_retryable() {
        let err = normalize_http(400, r#"{"error":{"message":"bad param"}}"#, None);
        assert_eq!(err.code, ProviderErrorCode::ProviderInvalidRequest);
        assert!(!err.retryable());
    }

    #[test]
    fn empty_body_gets_safe_message() {
        let err = normalize_http(500, "", None);
        assert_eq!(err.code, ProviderErrorCode::ProviderUnavailable);
        assert!(!err.safe_message.is_empty());
    }
}
