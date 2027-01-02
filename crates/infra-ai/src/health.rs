//! Provider 健康检查端口的占位实现（W3-10）。
//!
//! 协议适配器（openai_compatible / anthropic_messages）与真实健康检查在 W3-11 落地；
//! 在适配器注册之前，组合根注入本实现，连接测试返回明确的不可用错误，不伪造成功、
//! 不静默回退到未授权服务商（docs/08 §3.3、docs/16 §8.3）。

use domain::provider::{
    CredentialRefRecord, HealthCheckResult, ProviderHealthPort, ProviderRecord,
};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

/// 未注册协议适配器时的健康检查端口实现。
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableProviderHealthPort;

impl UnavailableProviderHealthPort {
    pub fn new() -> Self {
        Self
    }
}

impl ProviderHealthPort for UnavailableProviderHealthPort {
    async fn check(
        &self,
        _provider: &ProviderRecord,
        _credential: Option<&CredentialRefRecord>,
    ) -> Result<HealthCheckResult, AppError> {
        Err(AppError::new(
            ErrorCode::AI_PROVIDER_ERROR,
            "协议适配器尚未注册（直接 API 通道将在 W3-11 落地）",
            None,
            TraceId::generate(),
        ))
    }
}
