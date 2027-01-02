//! 直接 API 适配器契约测试（docs/08 §5.4、§5.6、§5.7、§9.2）。
//!
//! 全部经本地桩 HTTP 客户端完成，不打真实外网、不需要真实 Key；覆盖成功映射、
//! 鉴权失败不重试、5xx 重试后成功、Anthropic 系统提示与用量映射、未知用量为 NULL、
//! 传输超时归一化。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use domain::ai_provider::{
    AiMessage, AiProvider, AiRequest, HttpClient, HttpRequest, HttpResponse, HttpTransportError,
    MessageRole, ProviderErrorCode, TransportErrorKind, UsageSource,
};
use infra_ai::adapters::{AnthropicMessagesAdapter, OpenaiCompatibleAdapter};

enum MockResp {
    Ok(HttpResponse),
    Err(HttpTransportError),
}

#[derive(Clone)]
struct MockHttp {
    inner: Arc<MockInner>,
}

struct MockInner {
    responses: Mutex<VecDeque<MockResp>>,
    requests: Mutex<Vec<HttpRequest>>,
}

impl MockHttp {
    fn new(responses: Vec<MockResp>) -> Self {
        Self {
            inner: Arc::new(MockInner {
                responses: Mutex::new(VecDeque::from(responses)),
                requests: Mutex::new(Vec::new()),
            }),
        }
    }

    fn requests(&self) -> Vec<HttpRequest> {
        self.inner.requests.lock().expect("requests lock").clone()
    }
}

impl HttpClient for MockHttp {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, HttpTransportError> {
        self.inner
            .requests
            .lock()
            .expect("requests lock")
            .push(request);
        match self
            .inner
            .responses
            .lock()
            .expect("responses lock")
            .pop_front()
        {
            Some(MockResp::Ok(response)) => Ok(response),
            Some(MockResp::Err(error)) => Err(error),
            None => Err(HttpTransportError {
                kind: TransportErrorKind::Unknown,
                message: "no mock response queued".to_owned(),
            }),
        }
    }
}

fn ok(status: u16, body: &str) -> MockResp {
    MockResp::Ok(HttpResponse {
        status,
        headers: Vec::new(),
        body: body.to_owned(),
    })
}

fn sample_request() -> AiRequest {
    AiRequest {
        model_code: "gpt-4o".to_owned(),
        messages: vec![
            AiMessage {
                role: MessageRole::System,
                content: "be helpful".to_owned(),
            },
            AiMessage {
                role: MessageRole::User,
                content: "say hi".to_owned(),
            },
        ],
        response_schema: None,
        max_output_tokens: Some(256),
        temperature: Some(0.7),
        top_p: None,
        timeout_ms: None,
        metadata: serde_json::json!({ "task_id": "task-1" }),
    }
}

#[tokio::test]
async fn openai_success_maps_content_finish_and_usage() {
    let body = r#"{
        "id": "chat-1",
        "model": "gpt-4o",
        "choices": [{"finish_reason": "stop", "message": {"content": "Hello"}}],
        "usage": {"prompt_tokens": 100, "completion_tokens": 50, "total_tokens": 150,
            "prompt_tokens_details": {"cached_tokens": 20},
            "completion_tokens_details": {"reasoning_tokens": 5}}
    }"#;
    let http = MockHttp::new(vec![ok(200, body)]);
    let adapter = OpenaiCompatibleAdapter::new(
        "https://api.example.com",
        Some("sk-secret".to_owned()),
        http.clone(),
    );

    let response = adapter
        .complete(sample_request())
        .await
        .expect("complete ok");
    assert_eq!(response.content_text, "Hello");
    assert_eq!(response.model_echo.as_deref(), Some("gpt-4o"));

    let usage = response.usage.expect("usage reported");
    assert_eq!(usage.input_tokens, Some(100));
    assert_eq!(usage.output_tokens, Some(50));
    assert_eq!(usage.cached_input_tokens, Some(20));
    assert_eq!(usage.reasoning_tokens, Some(5));
    assert_eq!(usage.source, UsageSource::ProviderReported);

    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].url.ends_with("chat/completions"));
    let auth = requests[0]
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("authorization"));
    assert!(matches!(auth, Some((_, v)) if v == "Bearer sk-secret"));
}

#[tokio::test]
async fn openai_auth_failed_is_not_retried() {
    let http = MockHttp::new(vec![ok(401, r#"{"error":{"message":"invalid key"}}"#)]);
    let adapter = OpenaiCompatibleAdapter::new(
        "https://api.example.com",
        Some("sk-x".to_owned()),
        http.clone(),
    );

    let err = adapter
        .complete(sample_request())
        .await
        .expect_err("auth error");
    assert_eq!(err.code, ProviderErrorCode::ProviderAuthFailed);
    assert!(!err.retryable());
    assert_eq!(http.requests().len(), 1);
}

#[tokio::test]
async fn openai_5xx_retries_then_succeeds() {
    let http = MockHttp::new(vec![
        ok(503, "upstream"),
        ok(503, "upstream"),
        ok(
            200,
            r#"{"id":"c","choices":[{"finish_reason":"stop","message":{"content":"Ok"}}],"usage":{"prompt_tokens":10,"completion_tokens":4}}"#,
        ),
    ]);
    let adapter = OpenaiCompatibleAdapter::new(
        "https://api.example.com",
        Some("sk-x".to_owned()),
        http.clone(),
    );

    let response = adapter.complete(sample_request()).await.expect("recovered");
    assert_eq!(response.content_text, "Ok");
    assert_eq!(http.requests().len(), 3);
}

#[tokio::test]
async fn anthropic_success_maps_system_and_usage() {
    let body = r#"{
        "id": "msg-1",
        "model": "claude-3",
        "stop_reason": "end_turn",
        "content": [{"type": "text", "text": "Hi"}],
        "usage": {"input_tokens": 80, "output_tokens": 30, "cache_read_input_tokens": 10}
    }"#;
    let http = MockHttp::new(vec![ok(200, body)]);
    let adapter = AnthropicMessagesAdapter::new(
        "https://api.anthropic.com",
        Some("sk-ant".to_owned()),
        http.clone(),
    );

    let response = adapter
        .complete(sample_request())
        .await
        .expect("complete ok");
    assert_eq!(response.content_text, "Hi");
    let usage = response.usage.expect("usage reported");
    assert_eq!(usage.input_tokens, Some(80));
    assert_eq!(usage.output_tokens, Some(30));
    assert_eq!(usage.cached_input_tokens, Some(10));

    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].url.ends_with("v1/messages"));
    assert!(
        requests[0].body.contains("be helpful"),
        "system prompt mapped into request body"
    );
    let api_key_header = requests[0]
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("x-api-key"));
    assert!(matches!(api_key_header, Some((_, v)) if v == "sk-ant"));
}

#[tokio::test]
async fn missing_usage_is_null_not_zero() {
    let body =
        r#"{"id":"c","choices":[{"finish_reason":"stop","message":{"content":"No usage"}}]}"#;
    let http = MockHttp::new(vec![ok(200, body)]);
    let adapter = OpenaiCompatibleAdapter::new(
        "https://api.example.com",
        Some("sk-x".to_owned()),
        http.clone(),
    );

    let response = adapter
        .complete(sample_request())
        .await
        .expect("complete ok");
    assert!(response.usage.is_none());
}

#[tokio::test]
async fn transport_timeout_normalized_and_retryable() {
    let err = HttpTransportError {
        kind: TransportErrorKind::Timeout,
        message: "connect timed out".to_owned(),
    };
    let http = MockHttp::new(vec![
        MockResp::Err(err.clone()),
        MockResp::Err(err.clone()),
        MockResp::Err(err),
    ]);
    let adapter = OpenaiCompatibleAdapter::new(
        "https://api.example.com",
        Some("sk-x".to_owned()),
        http.clone(),
    );

    let err = adapter
        .complete(sample_request())
        .await
        .expect_err("timeout error");
    assert_eq!(err.code, ProviderErrorCode::ProviderTimeout);
    assert!(err.retryable());
    assert_eq!(http.requests().len(), 3);
}
