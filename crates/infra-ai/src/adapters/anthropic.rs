//! Anthropic Messages API 适配器（docs/08 §5.4）。
//!
//! 认证经 `x-api-key` 头与固定 `anthropic-version`；密钥只在内存持有，不进日志 / 错误 / 响应。
//! 系统提示映射到顶层 `system` 字段，与 `messages` 分离。

use std::time::Duration;

use domain::ai_provider::{
    AiProvider, AiProviderError, AiRequest, AiResponse, FinishReason, HttpClient, HttpMethod,
    HttpRequest, MessageRole, ProtocolType, ProviderErrorCode, UsageRecord, UsageSource,
};
use serde_json::Value;

use super::is_success;
use crate::error::{normalize_http, normalize_transport};
use crate::retry::RetryPolicy;

const DEFAULT_TIMEOUT_MS: i64 = 120_000;
const ANTHROPIC_VERSION: &str = "2023-06-01";

fn join_url(base: &str, path: &str) -> String {
    let base = base.trim_end_matches('/');
    let path = path.trim_start_matches('/');
    format!("{base}/{path}")
}

fn opt_i64(value: Option<&Value>, key: &str) -> Option<i64> {
    value
        .and_then(|v| v.get(key))
        .and_then(serde_json::Value::as_i64)
}

fn parse_usage(usage: Option<&Value>) -> Option<UsageRecord> {
    let usage = usage?;
    let input_tokens = opt_i64(Some(usage), "input_tokens");
    let output_tokens = opt_i64(Some(usage), "output_tokens");
    let cached_input_tokens = usage
        .get("cache_read_input_tokens")
        .and_then(serde_json::Value::as_i64);
    if input_tokens.is_none() && output_tokens.is_none() {
        return None;
    }
    Some(UsageRecord {
        input_tokens,
        output_tokens,
        cached_input_tokens,
        reasoning_tokens: None,
        total_tokens: None,
        source: UsageSource::ProviderReported,
    })
}

fn map_stop_reason(raw: Option<&str>) -> FinishReason {
    match raw {
        Some("end_turn") | Some("stop_sequence") => FinishReason::Stop,
        Some("max_tokens") => FinishReason::Length,
        Some("tool_use") => FinishReason::ToolCall,
        Some("error") => FinishReason::Error,
        _ => FinishReason::Unknown,
    }
}

/// Anthropic Messages 适配器。
#[derive(Clone)]
pub struct AnthropicMessagesAdapter<H: HttpClient> {
    base_url: String,
    api_key: Option<String>,
    http: H,
    retry: RetryPolicy,
}

impl<H: HttpClient> AnthropicMessagesAdapter<H> {
    pub fn new(base_url: impl Into<String>, api_key: Option<String>, http: H) -> Self {
        Self {
            base_url: base_url.into(),
            api_key,
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn build_complete_body(request: &AiRequest) -> Value {
        let system_parts: Vec<&str> = request
            .messages
            .iter()
            .filter(|m| m.role == MessageRole::System)
            .map(|m| m.content.as_str())
            .collect();
        let messages: Vec<Value> = request
            .messages
            .iter()
            .filter(|m| m.role != MessageRole::System)
            .map(|m| {
                serde_json::json!({
                    "role": m.role.as_str(),
                    "content": m.content,
                })
            })
            .collect();

        let mut obj = serde_json::Map::new();
        obj.insert("model".to_owned(), Value::from(request.model_code.clone()));
        obj.insert("messages".to_owned(), Value::from(messages));
        // 未配置输出上限时省略字段，交由模型默认值，不在适配器写死上限（docs/08 §5.2）。
        if let Some(max_tokens) = request.max_output_tokens {
            obj.insert("max_tokens".to_owned(), Value::from(max_tokens));
        }

        if !system_parts.is_empty() {
            obj.insert("system".to_owned(), Value::from(system_parts.join("\n\n")));
        }
        if let Some(temperature) = request.temperature {
            obj.insert("temperature".to_owned(), Value::from(temperature));
        }
        if let Some(top_p) = request.top_p {
            obj.insert("top_p".to_owned(), Value::from(top_p));
        }
        Value::Object(obj)
    }

    async fn send_once_complete(&self, request: &AiRequest) -> Result<AiResponse, AiProviderError> {
        let body = Self::build_complete_body(request);
        let url = join_url(&self.base_url, "v1/messages");
        let timeout_ms = request.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS);

        let mut headers = vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Accept".to_owned(), "application/json".to_owned()),
            ("anthropic-version".to_owned(), ANTHROPIC_VERSION.to_owned()),
        ];
        if let Some(api_key) = &self.api_key {
            headers.push(("x-api-key".to_owned(), api_key.clone()));
        }

        let response = self
            .http
            .send(HttpRequest {
                method: HttpMethod::Post,
                url,
                headers,
                body: body.to_string(),
                timeout_ms,
            })
            .await
            .map_err(|e| AiProviderError::new(normalize_transport(&e.kind), e.message))?;

        let request_id = response
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("request-id"))
            .map(|(_, v)| v.clone());

        if !is_success(response.status) {
            return Err(normalize_http(response.status, &response.body, request_id));
        }

        let parsed: Value = serde_json::from_str(&response.body).map_err(|_| {
            AiProviderError::new(ProviderErrorCode::OutputInvalid, "服务商响应不是合法 JSON")
        })?;

        let content = parsed
            .get("content")
            .and_then(serde_json::Value::as_array)
            .and_then(|arr| {
                arr.iter()
                    .find_map(|item| item.get("text").and_then(serde_json::Value::as_str))
            })
            .unwrap_or_default()
            .to_owned();
        let finish_reason = map_stop_reason(
            parsed
                .get("stop_reason")
                .and_then(serde_json::Value::as_str),
        );
        let usage = parse_usage(parsed.get("usage"));
        let model_echo = parsed
            .get("model")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let provider_request_id = parsed
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .or(request_id);

        Ok(AiResponse {
            content_text: content,
            structured_json: None,
            parse_error: None,
            finish_reason,
            usage,
            model_echo,
            provider_request_id,
        })
    }

    async fn send_once_list_models(&self) -> Result<Vec<String>, AiProviderError> {
        let mut headers = vec![
            ("Accept".to_owned(), "application/json".to_owned()),
            ("anthropic-version".to_owned(), ANTHROPIC_VERSION.to_owned()),
        ];
        if let Some(api_key) = &self.api_key {
            headers.push(("x-api-key".to_owned(), api_key.clone()));
        }
        let response = self
            .http
            .send(HttpRequest {
                method: HttpMethod::Get,
                url: join_url(&self.base_url, "v1/models"),
                headers,
                body: String::new(),
                timeout_ms: DEFAULT_TIMEOUT_MS,
            })
            .await
            .map_err(|e| AiProviderError::new(normalize_transport(&e.kind), e.message))?;

        if !is_success(response.status) {
            return Err(normalize_http(response.status, &response.body, None));
        }
        let parsed: Value = serde_json::from_str(&response.body).map_err(|_| {
            AiProviderError::new(
                ProviderErrorCode::OutputInvalid,
                "模型目录响应不是合法 JSON",
            )
        })?;
        let ids = parsed
            .get("data")
            .and_then(serde_json::Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| item.get("id").and_then(serde_json::Value::as_str))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(ids)
    }
}

impl<H: HttpClient> AiProvider for AnthropicMessagesAdapter<H> {
    fn protocol_type(&self) -> ProtocolType {
        ProtocolType::AnthropicMessages
    }

    async fn complete(&self, request: AiRequest) -> Result<AiResponse, AiProviderError> {
        let mut attempt = 0;
        loop {
            match self.send_once_complete(&request).await {
                Ok(resp) => return Ok(resp),
                Err(err) => {
                    if !err.retryable() || !self.retry.has_next_attempt(attempt) {
                        return Err(err);
                    }
                    let backoff = self.retry.backoff_ms(attempt);
                    tokio::time::sleep(Duration::from_millis(backoff)).await;
                    attempt += 1;
                }
            }
        }
    }

    async fn list_models(&self) -> Result<Vec<String>, AiProviderError> {
        self.send_once_list_models().await
    }

    async fn health_check(&self) -> Result<domain::provider::HealthCheckResult, AiProviderError> {
        match self.list_models().await {
            Ok(_) => Ok(domain::provider::HealthCheckResult {
                success: true,
                latency_ms: None,
                error_code: None,
                safe_detail: None,
            }),
            Err(err) => Ok(domain::provider::HealthCheckResult {
                success: false,
                latency_ms: None,
                error_code: Some(err.code.as_str().to_owned()),
                safe_detail: Some(err.safe_message),
            }),
        }
    }
}
