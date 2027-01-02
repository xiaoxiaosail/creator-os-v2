//! 直接 API 协议适配器集合（docs/08 §5.4）。

pub mod anthropic;
pub mod openai;

pub use anthropic::AnthropicMessagesAdapter;
pub use openai::OpenaiCompatibleAdapter;

use domain::ai_provider::{
    AiProvider, AiProviderError, AiRequest, AiResponse, HttpClient, ProtocolType,
};
use domain::provider::HealthCheckResult;

/// 按协议选择的具体适配器枚举；工厂据此在不引入 trait 对象的前提下装配适配器。
pub enum ProviderAdapter<H: HttpClient> {
    Openai(OpenaiCompatibleAdapter<H>),
    Anthropic(AnthropicMessagesAdapter<H>),
}

impl<H: HttpClient + Clone> Clone for ProviderAdapter<H> {
    fn clone(&self) -> Self {
        match self {
            Self::Openai(adapter) => Self::Openai(adapter.clone()),
            Self::Anthropic(adapter) => Self::Anthropic(adapter.clone()),
        }
    }
}

impl<H: HttpClient> std::fmt::Debug for ProviderAdapter<H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Openai(_) => f.write_str("ProviderAdapter::Openai(..)"),
            Self::Anthropic(_) => f.write_str("ProviderAdapter::Anthropic(..)"),
        }
    }
}

impl<H: HttpClient> AiProvider for ProviderAdapter<H> {
    fn protocol_type(&self) -> ProtocolType {
        match self {
            Self::Openai(adapter) => adapter.protocol_type(),
            Self::Anthropic(adapter) => adapter.protocol_type(),
        }
    }

    async fn complete(&self, request: AiRequest) -> Result<AiResponse, AiProviderError> {
        match self {
            Self::Openai(adapter) => adapter.complete(request).await,
            Self::Anthropic(adapter) => adapter.complete(request).await,
        }
    }

    async fn list_models(&self) -> Result<Vec<String>, AiProviderError> {
        match self {
            Self::Openai(adapter) => adapter.list_models().await,
            Self::Anthropic(adapter) => adapter.list_models().await,
        }
    }

    async fn health_check(&self) -> Result<HealthCheckResult, AiProviderError> {
        match self {
            Self::Openai(adapter) => adapter.health_check().await,
            Self::Anthropic(adapter) => adapter.health_check().await,
        }
    }
}

/// HTTP 2xx 视为成功。
pub(crate) fn is_success(status: u16) -> bool {
    (200..300).contains(&status)
}
