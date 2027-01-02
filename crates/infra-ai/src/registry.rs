//! 按协议类型装配 Provider 适配器（docs/08 §5.9、§13.15）。
//!
//! 凭据密钥在装配时经 [`CredentialStore`] 读取并只在适配器内存持有；不落库、不进日志。
//! 本工厂不接触数据库 / 业务表；真实 HTTP 客户端随已批准传输依赖注入。

use domain::ai_provider::{HttpClient, ProtocolType, ProviderErrorCode};
use domain::port::{CredentialReference, CredentialStore};
use domain::provider::{CredentialRefRecord, ProviderRecord};

use crate::adapters::{AnthropicMessagesAdapter, OpenaiCompatibleAdapter, ProviderAdapter};

/// 按 Provider 配置与凭据引用装配对应协议适配器。
///
/// `http` 被移入适配器；调用方若需共享客户端，应在外部持有可克隆的共享客户端实现。
pub fn build_adapter<H: HttpClient>(
    provider: &ProviderRecord,
    credential: Option<&CredentialRefRecord>,
    store: &dyn CredentialStore,
    http: H,
) -> Result<ProviderAdapter<H>, domain::ai_provider::AiProviderError> {
    let api_key = match credential {
        Some(credential) => {
            let reference =
                CredentialReference::new(&credential.secure_storage_ref).map_err(|_| {
                    domain::ai_provider::AiProviderError::new(
                        ProviderErrorCode::CredentialNotConfigured,
                        "凭据引用标识无效",
                    )
                })?;
            let secret = store.get(&reference).map_err(|_| {
                domain::ai_provider::AiProviderError::new(
                    ProviderErrorCode::CredentialNotConfigured,
                    "凭据读取失败，请检查安全存储",
                )
            })?;
            Some(String::from_utf8_lossy(secret.expose()).into_owned())
        }
        None => None,
    };

    let protocol = ProtocolType::from_code(&provider.protocol_type).ok_or_else(|| {
        domain::ai_provider::AiProviderError::new(
            ProviderErrorCode::ProviderUnknownError,
            "未识别的协议类型",
        )
    })?;

    match protocol {
        ProtocolType::OpenaiCompatible => Ok(ProviderAdapter::Openai(
            OpenaiCompatibleAdapter::new(&provider.api_base_url, api_key, http),
        )),
        ProtocolType::AnthropicMessages => Ok(ProviderAdapter::Anthropic(
            AnthropicMessagesAdapter::new(&provider.api_base_url, api_key, http),
        )),
    }
}
