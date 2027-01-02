//! 直接 API 通道统一请求 / 响应 / 用量 / 错误模型与端口（docs/08 §5.1–5.6、§9）。
//!
//! 本模块只承载领域值对象、归一化错误码、端口契约与纯计算（成本估算）；不依赖
//! sqlx / tokio / tauri / reqwest / keyring 等基础设施类型（docs/06 §5.1，M0-N-08）。
//! HTTP 传输经 [`HttpClient`] 端口抽象，真实传输实现由 infra-ai 在已批准 HTTP 客户端上落地。

use serde::Serialize;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::provider::{HealthCheckResult, ProviderModelRecord};

// ---------------------------------------------------------------------------
// 协议类型 / 消息角色 / 结束原因 / 用量来源
// ---------------------------------------------------------------------------

/// 直接 API 协议类型（docs/08 §5.4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolType {
    /// OpenAI Chat Completions 兼容协议。
    OpenaiCompatible,
    /// Claude Messages API（Anthropic）。
    AnthropicMessages,
}

impl ProtocolType {
    pub const ALL: &'static [Self] = &[Self::OpenaiCompatible, Self::AnthropicMessages];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenaiCompatible => "openai_compatible",
            Self::AnthropicMessages => "anthropic_messages",
        }
    }

    /// 由稳定代码解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "openai_compatible" => Some(Self::OpenaiCompatible),
            "anthropic_messages" => Some(Self::AnthropicMessages),
            _ => None,
        }
    }
}

/// 统一消息角色（docs/08 §5.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    System,
    User,
    Assistant,
}

impl MessageRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "user" => Some(Self::User),
            "assistant" => Some(Self::Assistant),
            _ => None,
        }
    }
}

/// 归一化结束原因（docs/08 §5.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    Stop,
    Length,
    ContentFilter,
    ToolCall,
    Error,
    Unknown,
}

impl FinishReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Length => "length",
            Self::ContentFilter => "content_filter",
            Self::ToolCall => "tool_call",
            Self::Error => "error",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "stop" => Some(Self::Stop),
            "length" => Some(Self::Length),
            "content_filter" => Some(Self::ContentFilter),
            "tool_call" => Some(Self::ToolCall),
            "error" => Some(Self::Error),
            _ => Some(Self::Unknown),
        }
    }
}

/// 用量来源（docs/08 §9.2、docs/04 V1.2.5 `ai_usage_records.usage_source`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    ProviderReported,
    Estimated,
    Unknown,
}

impl UsageSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProviderReported => "provider_reported",
            Self::Estimated => "estimated",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "provider_reported" => Some(Self::ProviderReported),
            "estimated" => Some(Self::Estimated),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 归一化错误码（docs/08 §5.6）
// ---------------------------------------------------------------------------

/// 适配器归一化错误码；应用层错误码映射见 [`ProviderErrorCode::app_error_code`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderErrorCode {
    ProviderAuthFailed,
    CredentialNotConfigured,
    ProviderRateLimited,
    ProviderTimeout,
    ProviderUnavailable,
    ProviderInvalidRequest,
    ProviderModelNotFound,
    ContextLimitExceeded,
    ContentFiltered,
    QuotaExceeded,
    OutputInvalid,
    Cancelled,
    ProviderUnknownError,
}

impl ProviderErrorCode {
    /// 稳定错误码字符串（docs/08 §5.6 左列）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProviderAuthFailed => "PROVIDER_AUTH_FAILED",
            Self::CredentialNotConfigured => "CREDENTIAL_NOT_CONFIGURED",
            Self::ProviderRateLimited => "PROVIDER_RATE_LIMITED",
            Self::ProviderTimeout => "PROVIDER_TIMEOUT",
            Self::ProviderUnavailable => "PROVIDER_UNAVAILABLE",
            Self::ProviderInvalidRequest => "PROVIDER_INVALID_REQUEST",
            Self::ProviderModelNotFound => "PROVIDER_MODEL_NOT_FOUND",
            Self::ContextLimitExceeded => "CONTEXT_LIMIT_EXCEEDED",
            Self::ContentFiltered => "CONTENT_FILTERED",
            Self::QuotaExceeded => "QUOTA_EXCEEDED",
            Self::OutputInvalid => "OUTPUT_INVALID",
            Self::Cancelled => "CANCELLED",
            Self::ProviderUnknownError => "PROVIDER_UNKNOWN_ERROR",
        }
    }

    /// 是否可由适配器自动重试（docs/08 §5.6、§5.7）。
    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::ProviderRateLimited | Self::ProviderTimeout | Self::ProviderUnavailable
        )
    }

    /// 映射到 shared 冻结应用错误码（docs/08 §5.6 右列）。
    pub fn app_error_code(self) -> ErrorCode {
        match self {
            Self::CredentialNotConfigured => ErrorCode::CREDENTIAL_NOT_CONFIGURED,
            Self::ProviderRateLimited => ErrorCode::PROVIDER_RATE_LIMITED,
            Self::ProviderTimeout => ErrorCode::PROVIDER_TIMEOUT,
            Self::Cancelled => ErrorCode::TASK_CANCELLED,
            _ => ErrorCode::AI_PROVIDER_ERROR,
        }
    }
}

// ---------------------------------------------------------------------------
// 请求 / 响应 / 用量值对象
// ---------------------------------------------------------------------------

/// 统一消息（docs/08 §5.2）。
#[derive(Debug, Clone)]
pub struct AiMessage {
    pub role: MessageRole,
    pub content: String,
}

/// 统一完成请求（docs/08 §5.2）。`metadata` 不随请求发给服务商。
#[derive(Debug, Clone)]
pub struct AiRequest {
    pub model_code: String,
    pub messages: Vec<AiMessage>,
    pub response_schema: Option<serde_json::Value>,
    pub max_output_tokens: Option<i64>,
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub timeout_ms: Option<i64>,
    pub metadata: serde_json::Value,
}

/// 归一化用量记录；未知子项保持 `None`，不填 0（docs/08 §9.2、docs/04 V1.2.5）。
#[derive(Debug, Clone, PartialEq)]
pub struct UsageRecord {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cached_input_tokens: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub source: UsageSource,
}

/// 成本拆分（最小货币单位整数）；价格缺失时整体成本为 `None`。
#[derive(Debug, Clone, PartialEq)]
pub struct CostBreakdown {
    pub input_cost_minor: i64,
    pub output_cost_minor: i64,
    pub cached_cost_minor: i64,
    pub estimated_cost_minor: i64,
    pub currency_code: Option<String>,
}

/// 统一完成响应（docs/08 §5.3）。
#[derive(Debug, Clone)]
pub struct AiResponse {
    pub content_text: String,
    pub structured_json: Option<serde_json::Value>,
    pub parse_error: Option<String>,
    pub finish_reason: FinishReason,
    pub usage: Option<UsageRecord>,
    pub model_echo: Option<String>,
    pub provider_request_id: Option<String>,
}

// ---------------------------------------------------------------------------
// HTTP 传输端口（真实客户端在 infra-ai 已批准依赖上落地）
// ---------------------------------------------------------------------------

/// HTTP 方法。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
}

impl HttpMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }
}

/// 传输层请求（不含密钥在日志中的回显；密钥只经 header 注入）。
#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub timeout_ms: i64,
}

/// 传输层响应。
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// 传输失败类别（连接 / 网络 / TLS / 超时）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportErrorKind {
    Timeout,
    Connect,
    Network,
    Tls,
    Unknown,
}

/// 传输层错误；`message` 为脱敏短描述，不含认证头与密钥。
#[derive(Debug, Clone)]
pub struct HttpTransportError {
    pub kind: TransportErrorKind,
    pub message: String,
}

/// HTTP 客户端端口；真实实现负责 TLS 校验与连接管理（docs/08 §11.3）。
#[allow(async_fn_in_trait)]
pub trait HttpClient {
    /// 发起一次 HTTP 请求；传输层错误以 [`HttpTransportError`] 返回。
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, HttpTransportError>;
}

// ---------------------------------------------------------------------------
// 适配器错误
// ---------------------------------------------------------------------------

/// 适配器归一化错误；`safe_message` 为脱敏短描述，不含密钥 / 认证头 / 完整引用。
#[derive(Debug, Clone)]
pub struct AiProviderError {
    pub code: ProviderErrorCode,
    pub safe_message: String,
    pub provider_request_id: Option<String>,
}

impl AiProviderError {
    pub fn new(code: ProviderErrorCode, safe_message: impl Into<String>) -> Self {
        Self {
            code,
            safe_message: safe_message.into(),
            provider_request_id: None,
        }
    }

    pub fn with_request_id(mut self, request_id: Option<String>) -> Self {
        self.provider_request_id = request_id;
        self
    }

    pub fn retryable(&self) -> bool {
        self.code.retryable()
    }

    /// 映射为 shared 应用层错误信封（供 application / Worker 落库）。
    pub fn to_app_error(&self, trace: &TraceId) -> AppError {
        AppError::new(
            self.code.app_error_code(),
            self.safe_message.clone(),
            None,
            trace.clone(),
        )
    }
}

// ---------------------------------------------------------------------------
// Provider 适配器端口（docs/08 §5.1）
// ---------------------------------------------------------------------------

/// 直接 API 适配器；业务模块与调度层只依赖该端口，不依赖具体服务商 SDK。
#[allow(async_fn_in_trait)]
pub trait AiProvider {
    /// 适配器实现的协议类型。
    fn protocol_type(&self) -> ProtocolType;

    /// 发起一次结构化 / 文本完成请求。
    async fn complete(&self, request: AiRequest) -> Result<AiResponse, AiProviderError>;

    /// 列出服务商当前可用模型标识（轻量目录查询）。
    async fn list_models(&self) -> Result<Vec<String>, AiProviderError>;

    /// 最小开销健康检查；返回归一化健康检查结果。
    async fn health_check(&self) -> Result<HealthCheckResult, AiProviderError>;
}

// ---------------------------------------------------------------------------
// 纯计算：按定价快照估算成本（docs/08 §9.3）
// ---------------------------------------------------------------------------

/// 非缓存输入口径：服务商将 cached 单独列出时，input_tokens 中已含 cached 部分，
/// 非缓存输入 = input_tokens - cached_input_tokens（不为负），避免重复计费。
fn non_cached_input(input_tokens: Option<i64>, cached: Option<i64>) -> i64 {
    match (input_tokens, cached) {
        (Some(input), Some(cached)) => (input - cached).max(0),
        (Some(input), None) => input,
        _ => 0,
    }
}

/// 四舍五入到最小货币单位（两位小数口径，正数 half-up）。
fn round_minor(value: f64) -> i64 {
    (value * 100.0).round() as i64
}

/// 按模型价格快照估算成本；任一参与项价格缺失时整体返回 `None`（不把缺失价格当 0）。
///
/// - 输入成本按非缓存输入 × `input_price_per_million`；
/// - 缓存输入按 `cached_input_price_per_million`；
/// - 输出成本按 `output_price_per_million`；
/// - 币种取自模型快照；无币种时成本为 `None`。
pub fn estimate_cost_minor(
    usage: &UsageRecord,
    model: &ProviderModelRecord,
) -> Option<CostBreakdown> {
    if usage.input_tokens.is_none() && usage.output_tokens.is_none() {
        return None;
    }
    let currency = model.currency_code.clone()?;

    let input_price = model.input_price_per_million?;
    let output_price = model.output_price_per_million?;
    let cached_price = model.cached_input_price_per_million?;

    let input = non_cached_input(usage.input_tokens, usage.cached_input_tokens);
    let cached = usage.cached_input_tokens.unwrap_or(0);
    let output = usage.output_tokens.unwrap_or(0);

    let input_cost = round_minor(input as f64 / 1_000_000.0 * input_price);
    let cached_cost = round_minor(cached as f64 / 1_000_000.0 * cached_price);
    let output_cost = round_minor(output as f64 / 1_000_000.0 * output_price);
    let total = input_cost + cached_cost + output_cost;

    Some(CostBreakdown {
        input_cost_minor: input_cost,
        output_cost_minor: output_cost,
        cached_cost_minor: cached_cost,
        estimated_cost_minor: total,
        currency_code: Some(currency),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(
        input_price: Option<f64>,
        output_price: Option<f64>,
        cached_price: Option<f64>,
        currency: Option<&str>,
    ) -> ProviderModelRecord {
        ProviderModelRecord {
            id: "model-1".to_owned(),
            provider_id: "provider-1".to_owned(),
            model_code: "gpt-4o".to_owned(),
            model_name: "GPT-4o".to_owned(),
            model_type: crate::provider::ModelType::Multimodal,
            supported_capabilities_json: None,
            context_window: Some(128_000),
            max_output_tokens: Some(16_384),
            input_price_per_million: input_price,
            output_price_per_million: output_price,
            cached_input_price_per_million: cached_price,
            currency_code: currency.map(str::to_owned),
            pricing_unit: Some("per_million_tokens".to_owned()),
            pricing_updated_at: None,
            model_metadata_json: None,
            status: crate::provider::ModelStatus::Enabled,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn protocol_type_roundtrip() {
        assert_eq!(ProtocolType::OpenaiCompatible.as_str(), "openai_compatible");
        assert_eq!(
            ProtocolType::from_code("anthropic_messages"),
            Some(ProtocolType::AnthropicMessages)
        );
        assert!(ProtocolType::from_code("unknown").is_none());
    }

    #[test]
    fn retryable_only_transient_codes() {
        assert!(ProviderErrorCode::ProviderRateLimited.retryable());
        assert!(ProviderErrorCode::ProviderTimeout.retryable());
        assert!(ProviderErrorCode::ProviderUnavailable.retryable());
        assert!(!ProviderErrorCode::ProviderAuthFailed.retryable());
        assert!(!ProviderErrorCode::ProviderInvalidRequest.retryable());
        assert!(!ProviderErrorCode::ContentFiltered.retryable());
    }

    #[test]
    fn cost_uses_snapshot_and_avoids_double_count() {
        let model = model(Some(2.5), Some(10.0), Some(1.25), Some("USD"));
        let usage = UsageRecord {
            input_tokens: Some(1_000),
            output_tokens: Some(500),
            cached_input_tokens: Some(200),
            reasoning_tokens: None,
            total_tokens: Some(1_500),
            source: UsageSource::ProviderReported,
        };
        let cost = estimate_cost_minor(&usage, &model).expect("cost should compute");
        // 非缓存输入 800：800/1e6*2.5；缓存 200：200/1e6*1.25；输出 500：500/1e6*10.0
        assert_eq!(cost.input_cost_minor, 0);
        assert_eq!(cost.cached_cost_minor, 0);
        assert_eq!(cost.output_cost_minor, 1);
        assert_eq!(cost.currency_code.as_deref(), Some("USD"));
    }

    #[test]
    fn cost_is_null_when_price_missing() {
        let model = model(Some(2.5), None, Some(1.25), Some("USD"));
        let usage = UsageRecord {
            input_tokens: Some(1_000),
            output_tokens: Some(500),
            cached_input_tokens: None,
            reasoning_tokens: None,
            total_tokens: None,
            source: UsageSource::ProviderReported,
        };
        assert!(estimate_cost_minor(&usage, &model).is_none());
    }

    #[test]
    fn cost_is_null_without_currency() {
        let model = model(Some(2.5), Some(10.0), Some(1.25), None);
        let usage = UsageRecord {
            input_tokens: Some(1_000),
            output_tokens: Some(500),
            cached_input_tokens: None,
            reasoning_tokens: None,
            total_tokens: None,
            source: UsageSource::ProviderReported,
        };
        assert!(estimate_cost_minor(&usage, &model).is_none());
    }

    #[test]
    fn unknown_usage_has_no_cost() {
        let model = model(Some(2.5), Some(10.0), Some(1.25), Some("USD"));
        let usage = UsageRecord {
            input_tokens: None,
            output_tokens: None,
            cached_input_tokens: None,
            reasoning_tokens: None,
            total_tokens: None,
            source: UsageSource::Unknown,
        };
        assert!(estimate_cost_minor(&usage, &model).is_none());
    }
}
