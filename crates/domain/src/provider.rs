//! AI Provider、模型目录与凭据引用的领域模型、校验规则与仓储端口（docs/08 §3、§4、§6、§10；
//! docs/04 V1.2.5 `ai_providers` / `ai_provider_models` / `ai_credentials_refs`）。
//!
//! 本模块只承载领域实体、状态、校验与端口契约；不出现 SQL、sqlx、tokio、tauri、reqwest、
//! keyring 等基础设施类型（docs/06 §5.1，M0-N-08）。SQLite 适配器在 `infra-sqlite`，
//! 协议适配器在 `infra-ai`（W3-11 落地）。
//!
//! 安全红线（docs/16 §3.2/§4）：API Key / 明文密钥不落库、不进日志；本模块只处理
//! 凭据引用元数据，密钥本体经 domain 端口 [`CredentialStore`] 存入操作系统安全存储。

use std::future::Future;

use serde::Serialize;

use shared::audit::AuditEntry;
use shared::error::AppError;

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// Provider 类型（docs/08 §3.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderType {
    /// 托管服务商。
    HostedApi,
    /// 兼容协议网关 / 第三方兼容服务。
    CompatibleApi,
    /// 本地或内网端点。
    LocalEndpoint,
}

impl ProviderType {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[Self::HostedApi, Self::CompatibleApi, Self::LocalEndpoint];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HostedApi => "hosted_api",
            Self::CompatibleApi => "compatible_api",
            Self::LocalEndpoint => "local_endpoint",
        }
    }

    /// 由稳定代码解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "hosted_api" => Some(Self::HostedApi),
            "compatible_api" => Some(Self::CompatibleApi),
            "local_endpoint" => Some(Self::LocalEndpoint),
            _ => None,
        }
    }
}

/// Provider 生命周期状态（docs/08 §3.2、§12）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderStatus {
    Enabled,
    Disabled,
}

impl ProviderStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
        }
    }

    /// 由稳定代码解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "enabled" => Some(Self::Enabled),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }
}

/// 模型类型（docs/08 §4.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelType {
    Text,
    Multimodal,
    Embedding,
    Other,
}

impl ModelType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Multimodal => "multimodal",
            Self::Embedding => "embedding",
            Self::Other => "other",
        }
    }

    /// 由稳定代码解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "text" => Some(Self::Text),
            "multimodal" => Some(Self::Multimodal),
            "embedding" => Some(Self::Embedding),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

/// 模型目录状态（docs/08 §4.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    Enabled,
    Disabled,
}

impl ModelStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
        }
    }

    /// 由稳定代码解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "enabled" => Some(Self::Enabled),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }
}

/// 凭据引用状态（docs/08 §6.2、§12）；密钥本体不在本表。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialRefStatus {
    Valid,
    Invalid,
    Unconfigured,
    Disabled,
}

impl CredentialRefStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Invalid => "invalid",
            Self::Unconfigured => "unconfigured",
            Self::Disabled => "disabled",
        }
    }

    /// 由稳定代码解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "valid" => Some(Self::Valid),
            "invalid" => Some(Self::Invalid),
            "unconfigured" => Some(Self::Unconfigured),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 记录结构
// ---------------------------------------------------------------------------

/// Provider 持久化记录（docs/08 §3.1、docs/04 V1.2.5 `ai_providers`）。
#[derive(Debug, Clone, Serialize)]
pub struct ProviderRecord {
    pub id: String,
    pub provider_code: String,
    pub provider_name: String,
    pub provider_type: ProviderType,
    pub api_base_url: String,
    pub protocol_type: String,
    pub status: ProviderStatus,
    pub default_credential_ref_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 模型目录持久化记录（docs/08 §4.1、docs/04 V1.2.5 `ai_provider_models`）。
#[derive(Debug, Clone, Serialize)]
pub struct ProviderModelRecord {
    pub id: String,
    pub provider_id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_type: ModelType,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i64>,
    pub max_output_tokens: Option<i64>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub pricing_updated_at: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: ModelStatus,
    pub created_at: String,
    pub updated_at: String,
}

/// 凭据引用持久化记录（docs/08 §6.2、docs/04 V1.2.5 `ai_credentials_refs`）。
///
/// 只存安全存储引用；`secure_storage_ref` 完整值不得进日志 / 界面 / 响应。
#[derive(Debug, Clone, Serialize)]
pub struct CredentialRefRecord {
    pub id: String,
    pub provider_id: String,
    pub credential_name: String,
    pub secure_storage_type: String,
    pub secure_storage_ref: String,
    pub credential_status: CredentialRefStatus,
    pub last_verified_at: Option<String>,
    pub last_error_code: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

// ---------------------------------------------------------------------------
// 新建 / 更新命令
// ---------------------------------------------------------------------------

/// 新建 Provider 命令。
#[derive(Debug, Clone)]
pub struct NewProvider {
    pub provider_code: String,
    pub provider_name: String,
    pub provider_type: ProviderType,
    pub api_base_url: String,
    pub protocol_type: String,
    pub default_credential_ref_id: Option<String>,
}

/// 更新 Provider 命令；仅允许修改名称、地址、协议与状态。
#[derive(Debug, Clone)]
pub struct UpdateProvider {
    pub provider_name: Option<String>,
    pub api_base_url: Option<String>,
    pub protocol_type: Option<String>,
    pub status: Option<ProviderStatus>,
    /// `None` 不改动默认凭据；`Some(None)` 解除绑定；`Some(Some(id))` 绑定到指定凭据引用。
    pub default_credential_ref_id: Option<Option<String>>,
}

/// 新建模型目录命令。
#[derive(Debug, Clone)]
pub struct NewModel {
    pub provider_id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_type: ModelType,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i64>,
    pub max_output_tokens: Option<i64>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: ModelStatus,
}

/// 更新模型目录命令。
#[derive(Debug, Clone)]
pub struct UpdateModel {
    pub model_name: Option<String>,
    pub model_type: Option<ModelType>,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i64>,
    pub max_output_tokens: Option<i64>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: Option<ModelStatus>,
}

/// 新建 / 覆盖凭据引用命令（密钥本体由调用方经 [`CredentialStore`] 写入）。
#[derive(Debug, Clone)]
pub struct NewCredentialRef {
    pub provider_id: String,
    pub credential_name: String,
    pub secure_storage_type: String,
    pub secure_storage_ref: String,
    pub credential_status: CredentialRefStatus,
    pub last_error_code: Option<String>,
}

// ---------------------------------------------------------------------------
// 校验规则（纯领域逻辑，不触库 / 不触网）
// ---------------------------------------------------------------------------

/// 归一化 API 基础地址：去首尾空白、去除末尾多余斜杠。
pub fn normalize_base_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    trimmed.to_owned()
}

/// 校验 Provider 编码：小写 snake_case（`[a-z][a-z0-9_]*`）。
pub fn validate_provider_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// 校验 API 基础地址（docs/08 §3.4、docs/16 §8.3）：
/// hosted / compatible 必须 https；local_endpoint 允许 http/https；
/// 拒绝携带 key/token 等凭据参数的 URL。
pub fn validate_base_url(provider_type: ProviderType, url: &str) -> Result<(), AppError> {
    let url = url.trim();
    if url.is_empty() {
        return Err(AppError::from_code(
            shared::error::ErrorCode::VALIDATION_FAILED,
            shared::trace::TraceId::generate(),
        ));
    }
    let lower = url.to_ascii_lowercase();
    let scheme = lower.split("://").next().unwrap_or("");
    match scheme {
        "https" => {}
        "http" => {
            if provider_type != ProviderType::LocalEndpoint {
                return Err(AppError::from_code(
                    shared::error::ErrorCode::VALIDATION_FAILED,
                    shared::trace::TraceId::generate(),
                ));
            }
        }
        _ => {
            return Err(AppError::from_code(
                shared::error::ErrorCode::VALIDATION_FAILED,
                shared::trace::TraceId::generate(),
            ))
        }
    }
    if let Some(query) = url.split('?').nth(1) {
        let q = query.to_ascii_lowercase();
        if q.contains("key=") || q.contains("token=") || q.contains("secret=") {
            return Err(AppError::from_code(
                shared::error::ErrorCode::VALIDATION_FAILED,
                shared::trace::TraceId::generate(),
            ));
        }
    }
    Ok(())
}

/// 校验定价口径（docs/08 §4.4）：任一价格非空时币种必填；未知价格保持 `None`，
/// 禁止填 0 伪装免费。
pub fn validate_pricing(
    input_price: Option<f64>,
    output_price: Option<f64>,
    cached_input_price: Option<f64>,
    currency_code: Option<&str>,
) -> Result<(), AppError> {
    let has_price = input_price.is_some() || output_price.is_some() || cached_input_price.is_some();
    if has_price {
        match currency_code.map(str::trim).filter(|c| !c.is_empty()) {
            Some(_) => {}
            None => {
                return Err(AppError::from_code(
                    shared::error::ErrorCode::VALIDATION_FAILED,
                    shared::trace::TraceId::generate(),
                ))
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 健康检查结果
// ---------------------------------------------------------------------------

/// 连接测试 / 健康检查结果（docs/08 §3.3、§10.1；不含密钥与认证头）。
#[derive(Debug, Clone, Serialize)]
pub struct HealthCheckResult {
    /// 是否成功；失败原因仅记录归一化错误码与脱敏短描述。
    pub success: bool,
    pub latency_ms: Option<i64>,
    pub error_code: Option<String>,
    pub safe_detail: Option<String>,
}

// ---------------------------------------------------------------------------
// 端口
// ---------------------------------------------------------------------------

/// Provider / 模型 / 凭据引用仓储端口（适配器在 infra-sqlite 实现）。
pub trait ProviderRepository: Send + Sync {
    /// 列出全部 Provider（按编码排序）。
    fn list_providers(&self) -> impl Future<Output = Result<Vec<ProviderRecord>, AppError>> + Send;

    /// 按主键读取 Provider；不存在返回 `Ok(None)`。
    fn find_provider(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<ProviderRecord>, AppError>> + Send;

    /// 按编码读取 Provider；不存在返回 `Ok(None)`。
    fn find_provider_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<ProviderRecord>, AppError>> + Send;

    /// 新建 Provider。
    fn create_provider(
        &self,
        cmd: NewProvider,
    ) -> impl Future<Output = Result<ProviderRecord, AppError>> + Send;

    /// 更新 Provider（名称 / 地址 / 协议 / 状态）。
    fn update_provider(
        &self,
        id: &str,
        cmd: UpdateProvider,
    ) -> impl Future<Output = Result<ProviderRecord, AppError>> + Send;

    /// 列出某 Provider 下的模型目录（按 model_code 排序）。
    fn list_models(
        &self,
        provider_id: &str,
    ) -> impl Future<Output = Result<Vec<ProviderModelRecord>, AppError>> + Send;

    /// 按主键读取模型；不存在返回 `Ok(None)`。
    fn find_model(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<ProviderModelRecord>, AppError>> + Send;

    /// 新建模型目录条目。
    fn create_model(
        &self,
        cmd: NewModel,
    ) -> impl Future<Output = Result<ProviderModelRecord, AppError>> + Send;

    /// 更新模型目录条目。
    fn update_model(
        &self,
        id: &str,
        cmd: UpdateModel,
    ) -> impl Future<Output = Result<ProviderModelRecord, AppError>> + Send;

    /// 列出某 Provider 下的凭据引用（按创建时间排序；不含密钥）。
    fn list_credentials(
        &self,
        provider_id: &str,
    ) -> impl Future<Output = Result<Vec<CredentialRefRecord>, AppError>> + Send;

    /// 按主键读取凭据引用；不存在返回 `Ok(None)`。
    fn find_credential(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<CredentialRefRecord>, AppError>> + Send;

    /// 幂等写入 / 覆盖凭据引用元数据（按 provider_id + credential_name 唯一定位）。
    fn upsert_credential(
        &self,
        cmd: NewCredentialRef,
    ) -> impl Future<Output = Result<CredentialRefRecord, AppError>> + Send;

    /// 删除凭据引用元数据；安全存储本体已由服务层先行清理。
    fn delete_credential(&self, id: &str) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 将指定凭据引用绑定为 Provider 默认凭据（归属校验由服务层完成）。
    fn bind_default_credential(
        &self,
        provider_id: &str,
        credential_ref_id: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 记录一次健康检查结果（docs/08 §10.1）。
    fn record_health_check(
        &self,
        provider_id: &str,
        credential_ref_id: Option<&str>,
        result: &HealthCheckResult,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 更新凭据引用的验证状态与最近错误码（脱敏）。
    fn update_credential_status(
        &self,
        id: &str,
        status: CredentialRefStatus,
        last_verified_at: Option<&str>,
        last_error_code: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Provider / 凭据操作审计端口（docs/16 §9.1、docs/08 §10.4）。
pub trait ProviderAuditPort {
    /// 追加写一条审计记录；实现方负责快照脱敏。
    fn record(&self, entry: AuditEntry) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Provider 健康检查端口（协议适配器在 W3-11 落地；当前组合根注入不可用实现）。
///
/// 适配器只在请求前经 [`CredentialStore`] 读取密钥并在内存持有；不向日志 / 响应 /
/// 审计泄露密钥与认证头。
pub trait ProviderHealthPort: Send + Sync {
    /// 对指定 Provider 发起最小开销连接测试；返回归一化健康检查结果。
    fn check(
        &self,
        provider: &ProviderRecord,
        credential: Option<&CredentialRefRecord>,
    ) -> impl Future<Output = Result<HealthCheckResult, AppError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_code_rules() {
        assert!(validate_provider_code("openai"));
        assert!(validate_provider_code("my_gateway"));
        assert!(!validate_provider_code("OpenAI"));
        assert!(!validate_provider_code(""));
        assert!(!validate_provider_code("_openai"));
    }

    #[test]
    fn base_url_rules() {
        let hosted = ProviderType::HostedApi;
        let local = ProviderType::LocalEndpoint;
        assert!(validate_base_url(hosted, "https://api.example.com/").is_ok());
        assert!(validate_base_url(hosted, "http://api.example.com").is_err());
        assert!(validate_base_url(local, "http://127.0.0.1:8080").is_ok());
        assert!(validate_base_url(local, "ftp://x").is_err());
        assert!(validate_base_url(hosted, "https://api.example.com/?key=sk-x").is_err());
        assert_eq!(
            normalize_base_url("https://api.example.com///"),
            "https://api.example.com"
        );
    }

    #[test]
    fn pricing_rules() {
        assert!(validate_pricing(None, None, None, None).is_ok());
        assert!(validate_pricing(Some(1.0), None, None, Some("CNY")).is_ok());
        assert!(validate_pricing(Some(1.0), None, None, None).is_err());
        assert!(validate_pricing(None, Some(2.0), None, None).is_err());
    }
}
