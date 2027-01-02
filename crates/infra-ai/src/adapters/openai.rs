//! OpenAI Chat Completions 兼容协议适配器（docs/08 §5.4）。
//!
//! 认证经 `Authorization: Bearer <API Key>`；密钥只在内存持有，不进入日志 / 错误 / 响应。
//! 适配器经 [`HttpClient`] 端口发请求，不直接绑定具体 HTTP 客户端实现。

use std::time::Duration;

use domain::ai_provider::{
    AiMessage, AiProvider, AiProviderError, AiRequest, AiResponse, FinishReason, HttpClient,
    HttpMethod, HttpRequest, ProtocolType, ProviderErrorCode, UsageRecord, UsageSource,
};
use serde_json::Value;

use super::is_success;
use crate::error::{normalize_http, normalize_transport};
use crate::retry::RetryPolicy;

const DEFAULT_TIMEOUT_MS: i64 = 120_000;

/// 拼接基础地址与路径（去除多余斜杠）。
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

/// 解析 OpenAI 用量字段；无任何 token 字段时返回 `None`。
fn parse_usage(usage: Option<&Value>) -> Option<UsageRecord> {
    let usage = usage?;
    let input_tokens = opt_i64(Some(usage), "prompt_tokens");
    let output_tokens = opt_i64(Some(usage), "completion_tokens");
    let cached_input_tokens = usage
        .pointer("/prompt_tokens_details/cached_tokens")
        .and_then(serde_json::Value::as_i64);
    let reasoning_tokens = usage
        .pointer("/completion_tokens_details/reasoning_tokens")
        .and_then(serde_json::Value::as_i64);
    let total_tokens = opt_i64(Some(usage), "total_tokens");
    if input_tokens.is_none() && output_tokens.is_none() {
        return None;
    }
    Some(UsageRecord {
        input_tokens,
        output_tokens,
        cached_input_tokens,
        reasoning_tokens,
        total_tokens,
        source: UsageSource::ProviderReported,
    })
}

fn map_finish_reason(raw: Option<&str>) -> FinishReason {
    match raw {
        Some("stop") => FinishReason::Stop,
        Some("length") => FinishReason::Length,
        Some("content_filter") => FinishReason::ContentFilter,
        Some("tool_calls") => FinishReason::ToolCall,
        Some("error") => FinishReason::Error,
        _ => FinishReason::Unknown,
    }
}

/// OpenAI 兼容适配器。
#[derive(Clone)]
pub struct OpenaiCompatibleAdapter<H: HttpClient> {
    base_url: String,
    api_key: Option<String>,
    http: H,
    retry: RetryPolicy,
}

impl<H: HttpClient> OpenaiCompatibleAdapter<H> {
    pub fn new(base_url: impl Into<String>, api_key: Option<String>, http: H) -> Self {
        Self {
            base_url: base_url.into(),
            api_key,
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn build_complete_body(request: &AiRequest) -> Value {
        let messages: Vec<Value> = request
            .messages
            .iter()
            .map(|m: &AiMessage| {
                serde_json::json!({
                    "role": m.role.as_str(),
                    "content": m.content,
                })
            })
            .collect();

        let mut obj = serde_json::Map::new();
        obj.insert("model".to_owned(), Value::from(request.model_code.clone()));
        obj.insert("messages".to_owned(), Value::from(messages));

        if let Some(max_tokens) = request.max_output_tokens {
            obj.insert("max_tokens".to_owned(), Value::from(max_tokens));
        }
        if let Some(temperature) = request.temperature {
            obj.insert("temperature".to_owned(), Value::from(temperature));
        }
        if let Some(top_p) = request.top_p {
            obj.insert("top_p".to_owned(), Value::from(top_p));
        }
        if request.response_schema.is_some() {
            obj.insert(
                "response_format".to_owned(),
                serde_json::json!({ "type": "json_object" }),
            );
        }
        Value::Object(obj)
    }

    async fn send_once_complete(&self, request: &AiRequest) -> Result<AiResponse, AiProviderError> {
        let body = Self::build_complete_body(request);
        let url = join_url(&self.base_url, "chat/completions");
        let timeout_ms = request.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS);

        let mut headers = vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Accept".to_owned(), "application/json".to_owned()),
        ];
        if let Some(api_key) = &self.api_key {
            headers.push(("Authorization".to_owned(), format!("Bearer {api_key}")));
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
            .find(|(k, _)| k.eq_ignore_ascii_case("x-request-id"))
            .map(|(_, v)| v.clone());

        if !is_success(response.status) {
            return Err(normalize_http(response.status, &response.body, request_id));
        }

        let parsed: Value = serde_json::from_str(&response.body).map_err(|_| {
            AiProviderError::new(ProviderErrorCode::OutputInvalid, "服务商响应不是合法 JSON")
        })?;

        let choice = parsed.pointer("/choices/0").ok_or_else(|| {
            AiProviderError::new(ProviderErrorCode::OutputInvalid, "响应缺少 choices")
        })?;
        let content = choice
            .pointer("/message/content")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let finish_reason = map_finish_reason(
            choice
                .pointer("/finish_reason")
                .and_then(serde_json::Value::as_str),
        );
        let usage = parse_usage(parsed.pointer("/usage"));
        let model_echo = parsed
            .pointer("/model")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let provider_request_id = parsed
            .pointer("/id")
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
        let mut headers = vec![("Accept".to_owned(), "application/json".to_owned())];
        if let Some(api_key) = &self.api_key {
            headers.push(("Authorization".to_owned(), format!("Bearer {api_key}")));
        }
        let response = self
            .http
            .send(HttpRequest {
                method: HttpMethod::Get,
                url: join_url(&self.base_url, "models"),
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

impl<H: HttpClient> AiProvider for OpenaiCompatibleAdapter<H> {
    fn protocol_type(&self) -> ProtocolType {
        ProtocolType::OpenaiCompatible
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
