//! Provider 管理、模型目录与凭据引用用例服务（docs/08 §3、§4、§6；docs/16 §3.2/§4/§9.1）。
//!
//! 分层约束（docs/06 §5.3）：本层只编排领域端口与仓储端口，不写 SQL、不触网；
//! 密钥本体经 domain 端口 [`CredentialStore`] 存入操作系统安全存储，本层与 IPC 层
//! 不读取、不回传密钥值；审计 / 快照只含引用元数据与脱敏后的错误码。

use domain::port::{CredentialError, CredentialReference, CredentialStore, SecretValue};
use domain::provider::{
    normalize_base_url, validate_base_url, validate_pricing, validate_provider_code,
    CredentialRefRecord, CredentialRefStatus, HealthCheckResult, ModelStatus, ModelType,
    NewCredentialRef, NewModel, NewProvider, ProviderAuditPort, ProviderHealthPort,
    ProviderModelRecord, ProviderRecord, ProviderRepository, ProviderStatus, ProviderType,
    UpdateModel, UpdateProvider,
};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 新建 Provider 入参（docs/08 §3.2）。
#[derive(Debug, Clone)]
pub struct CreateProviderInput {
    pub provider_code: String,
    pub provider_name: String,
    pub provider_type: String,
    pub api_base_url: String,
    pub protocol_type: String,
    pub default_credential_ref_id: Option<String>,
}

/// 更新 Provider 入参（仅名称 / 地址 / 协议 / 状态）。
#[derive(Debug, Clone)]
pub struct UpdateProviderInput {
    pub provider_name: Option<String>,
    pub api_base_url: Option<String>,
    pub protocol_type: Option<String>,
    pub status: Option<String>,
    /// `None` 不改动默认凭据；`Some(None)` 解除绑定；`Some(Some(id))` 绑定到指定凭据引用。
    pub default_credential_ref_id: Option<Option<String>>,
}

/// 新建模型目录入参（docs/08 §4.1）。
#[derive(Debug, Clone)]
pub struct CreateModelInput {
    pub provider_id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_type: String,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i64>,
    pub max_output_tokens: Option<i64>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: String,
}

/// 更新模型目录入参。
#[derive(Debug, Clone)]
pub struct UpdateModelInput {
    pub model_name: Option<String>,
    pub model_type: Option<String>,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i64>,
    pub max_output_tokens: Option<i64>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: Option<String>,
}

/// 凭据写入入参（密钥本体经 `secret` 单向传入，不落库、不进日志 / 事件）。
#[derive(Debug, Clone)]
pub struct SetCredentialInput {
    pub provider_id: String,
    pub credential_name: String,
    pub secure_storage_type: Option<String>,
}

const DEFAULT_PRICING_UNIT: &str = "per_million_tokens";
const DEFAULT_STORAGE_TYPE: &str = "windows_credential_manager";

/// Provider / 模型目录 / 凭据引用用例服务。
pub struct ProviderService<Repo, Audit, Store, Health> {
    repo: Repo,
    audit: Audit,
    store: Store,
    health: Health,
}

impl<Repo, Audit, Store, Health> ProviderService<Repo, Audit, Store, Health>
where
    Repo: ProviderRepository,
    Audit: ProviderAuditPort,
    Store: CredentialStore,
    Health: ProviderHealthPort,
{
    pub fn new(repo: Repo, audit: Audit, store: Store, health: Health) -> Self {
        Self {
            repo,
            audit,
            store,
            health,
        }
    }

    /// 列出全部 Provider（按编码排序）。
    pub async fn list_providers(&self, _trace: &TraceId) -> Result<Vec<ProviderRecord>, AppError> {
        let mut records = self.repo.list_providers().await?;
        records.sort_by(|a, b| a.provider_code.cmp(&b.provider_code));
        Ok(records)
    }

    /// 按主键读取 Provider；不存在返回 `NOT_FOUND`。
    pub async fn get_provider(
        &self,
        id: &str,
        trace: &TraceId,
    ) -> Result<ProviderRecord, AppError> {
        self.repo
            .find_provider(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 新建 Provider（编码 / 类型 / 地址 / 协议校验后落库）。
    pub async fn create_provider(
        &self,
        input: CreateProviderInput,
        trace: &TraceId,
    ) -> Result<ProviderRecord, AppError> {
        let code = input.provider_code.trim().to_owned();
        if !validate_provider_code(&code) {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        let provider_type = ProviderType::from_code(input.provider_type.trim())
            .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))?;
        let base_url = normalize_base_url(&input.api_base_url);
        validate_base_url(provider_type, &base_url)?;
        let protocol_type = input.protocol_type.trim().to_owned();
        if protocol_type.is_empty() {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        if self.repo.find_provider_by_code(&code).await?.is_some() {
            return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
        }

        let record = self
            .repo
            .create_provider(NewProvider {
                provider_code: code,
                provider_name: input.provider_name.trim().to_owned(),
                provider_type,
                api_base_url: base_url,
                protocol_type,
                default_credential_ref_id: input.default_credential_ref_id,
            })
            .await?;

        self.write_audit(
            ActorType::User,
            "provider.create",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "provider_code": record.provider_code,
                "provider_type": record.provider_type.as_str(),
                "protocol_type": record.protocol_type,
                "status": record.status.as_str(),
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 更新 Provider 名称 / 地址 / 协议 / 状态；地址或协议变更后须重新连接测试。
    pub async fn update_provider(
        &self,
        id: &str,
        input: UpdateProviderInput,
        trace: &TraceId,
    ) -> Result<ProviderRecord, AppError> {
        let existing = self.get_provider(id, trace).await?;
        let provider_type = existing.provider_type;

        let base_url = input.api_base_url.map(|raw| normalize_base_url(&raw));
        if let Some(url) = &base_url {
            validate_base_url(provider_type, url)?;
        }
        let protocol_type = input
            .protocol_type
            .as_ref()
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty());
        let status =
            match input.status.as_deref() {
                Some(raw) => Some(ProviderStatus::from_code(raw).ok_or_else(|| {
                    AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone())
                })?),
                None => None,
            };

        let default_credential_ref_id = match &input.default_credential_ref_id {
            Some(Some(ref_id)) => {
                let credential = self
                    .repo
                    .find_credential(ref_id)
                    .await?
                    .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
                if credential.provider_id != existing.id {
                    return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
                }
                Some(Some(ref_id.clone()))
            }
            Some(None) => Some(None),
            None => None,
        };

        let record = self
            .repo
            .update_provider(
                id,
                UpdateProvider {
                    provider_name: input.provider_name.map(|n| n.trim().to_owned()),
                    api_base_url: base_url,
                    protocol_type,
                    status,
                    default_credential_ref_id,
                },
            )
            .await?;

        self.write_audit(
            ActorType::User,
            "provider.update",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "provider_code": record.provider_code,
                "protocol_type": record.protocol_type,
                "status": record.status.as_str(),
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 列出某 Provider 下的模型目录（按 model_code 排序）。
    pub async fn list_models(
        &self,
        provider_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<ProviderModelRecord>, AppError> {
        self.get_provider(provider_id, trace).await?;
        let mut records = self.repo.list_models(provider_id).await?;
        records.sort_by(|a, b| a.model_code.cmp(&b.model_code));
        Ok(records)
    }

    /// 新建模型目录条目（价格未知保持 `None`；任一价格非空时币种必填）。
    pub async fn create_model(
        &self,
        input: CreateModelInput,
        trace: &TraceId,
    ) -> Result<ProviderModelRecord, AppError> {
        self.get_provider(&input.provider_id, trace).await?;
        let model_type = ModelType::from_code(input.model_type.trim())
            .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))?;
        validate_pricing(
            input.input_price_per_million,
            input.output_price_per_million,
            input.cached_input_price_per_million,
            input.currency_code.as_deref(),
        )?;
        let status = ModelStatus::from_code(input.status.trim())
            .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))?;

        let record = self
            .repo
            .create_model(NewModel {
                provider_id: input.provider_id,
                model_code: input.model_code.trim().to_owned(),
                model_name: input.model_name.trim().to_owned(),
                model_type,
                supported_capabilities_json: input.supported_capabilities_json,
                context_window: input.context_window,
                max_output_tokens: input.max_output_tokens,
                input_price_per_million: input.input_price_per_million,
                output_price_per_million: input.output_price_per_million,
                cached_input_price_per_million: input.cached_input_price_per_million,
                currency_code: input.currency_code,
                pricing_unit: input.pricing_unit.or(Some(DEFAULT_PRICING_UNIT.to_owned())),
                model_metadata_json: input.model_metadata_json,
                status,
            })
            .await?;

        self.write_audit(
            ActorType::User,
            "model.create",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "provider_id": record.provider_id,
                "model_code": record.model_code,
                "model_type": record.model_type.as_str(),
                "status": record.status.as_str(),
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 更新模型目录条目（改价必须更新 `pricing_updated_at`，由仓储层落时间戳）。
    pub async fn update_model(
        &self,
        id: &str,
        input: UpdateModelInput,
        trace: &TraceId,
    ) -> Result<ProviderModelRecord, AppError> {
        let existing = self
            .repo
            .find_model(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        validate_pricing(
            input
                .input_price_per_million
                .or(existing.input_price_per_million),
            input
                .output_price_per_million
                .or(existing.output_price_per_million),
            input
                .cached_input_price_per_million
                .or(existing.cached_input_price_per_million),
            input
                .currency_code
                .as_deref()
                .or(existing.currency_code.as_deref()),
        )?;
        let model_type =
            match input.model_type.as_deref() {
                Some(raw) => Some(ModelType::from_code(raw).ok_or_else(|| {
                    AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone())
                })?),
                None => None,
            };
        let status =
            match input.status.as_deref() {
                Some(raw) => Some(ModelStatus::from_code(raw).ok_or_else(|| {
                    AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone())
                })?),
                None => None,
            };

        let record = self
            .repo
            .update_model(
                id,
                UpdateModel {
                    model_name: input.model_name.map(|n| n.trim().to_owned()),
                    model_type,
                    supported_capabilities_json: input.supported_capabilities_json,
                    context_window: input.context_window,
                    max_output_tokens: input.max_output_tokens,
                    input_price_per_million: input.input_price_per_million,
                    output_price_per_million: input.output_price_per_million,
                    cached_input_price_per_million: input.cached_input_price_per_million,
                    currency_code: input.currency_code,
                    pricing_unit: input.pricing_unit,
                    model_metadata_json: input.model_metadata_json,
                    status,
                },
            )
            .await?;

        self.write_audit(
            ActorType::User,
            "model.update",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "provider_id": record.provider_id,
                "model_code": record.model_code,
                "status": record.status.as_str(),
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 列出某 Provider 下的凭据引用（不含密钥；完整引用由 DTO 层掩码）。
    pub async fn list_credentials(
        &self,
        provider_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<CredentialRefRecord>, AppError> {
        self.get_provider(provider_id, trace).await?;
        self.repo.list_credentials(provider_id).await
    }

    /// 写入（或覆盖）凭据：密钥经安全存储端口单向写入，库内只留引用元数据。
    pub async fn set_credential(
        &self,
        input: SetCredentialInput,
        secret: SecretValue,
        trace: &TraceId,
    ) -> Result<CredentialRefRecord, AppError> {
        let provider = self.get_provider(&input.provider_id, trace).await?;
        if secret.is_empty() {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        let secure_storage_type = input
            .secure_storage_type
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| DEFAULT_STORAGE_TYPE.to_owned());
        let reference =
            CredentialReference::new(format!("provider/{}/{}", provider.id, new_uuid()))
                .map_err(|e| map_credential_err(e, trace))?;

        self.store
            .set(&reference, secret)
            .map_err(|e| map_credential_err(e, trace))?;

        let record = self
            .repo
            .upsert_credential(NewCredentialRef {
                provider_id: provider.id.clone(),
                credential_name: input.credential_name.trim().to_owned(),
                secure_storage_type,
                secure_storage_ref: reference.as_str().to_owned(),
                credential_status: CredentialRefStatus::Unconfigured,
                last_error_code: None,
            })
            .await?;

        // Provider 尚无默认凭据时，本次保存的凭据引用自动绑定为默认凭据（供连接测试使用）。
        if provider.default_credential_ref_id.is_none() {
            self.repo
                .bind_default_credential(&provider.id, &record.id)
                .await?;
        }

        self.write_audit(
            ActorType::User,
            "credential.set",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "provider_id": provider.id,
                "credential_name": record.credential_name,
                "secure_storage_type": record.secure_storage_type,
                "credential_status": record.credential_status.as_str(),
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 删除凭据引用：先确认未被 Provider 设为默认凭据，再清理安全存储条目并删除引用元数据。
    pub async fn delete_credential(&self, id: &str, trace: &TraceId) -> Result<(), AppError> {
        let credential = self
            .repo
            .find_credential(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if let Some(provider) = self.repo.find_provider(&credential.provider_id).await? {
            if provider.default_credential_ref_id.as_deref() == Some(credential.id.as_str()) {
                return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
            }
        }

        let reference = CredentialReference::new(&credential.secure_storage_ref)
            .map_err(|e| map_credential_err(e, trace))?;
        match self.store.delete(&reference) {
            Ok(()) => {}
            Err(CredentialError::NotFound) => {}
            Err(other) => return Err(map_credential_err(other, trace)),
        }

        self.repo.delete_credential(id).await?;
        self.write_audit(
            ActorType::User,
            "credential.delete",
            id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "provider_id": credential.provider_id,
                "credential_name": credential.credential_name,
            })),
            trace,
        )
        .await?;
        Ok(())
    }

    /// 连接测试：经健康检查端口发起最小开销请求，结果落健康检查表并回写凭据状态。
    pub async fn test_provider(
        &self,
        id: &str,
        trace: &TraceId,
    ) -> Result<HealthCheckResult, AppError> {
        let provider = self.get_provider(id, trace).await?;
        let credential = match provider.default_credential_ref_id.as_deref() {
            Some(ref_id) => self.repo.find_credential(ref_id).await?,
            None => None,
        };

        let result = self.health.check(&provider, credential.as_ref()).await?;
        self.repo
            .record_health_check(
                &provider.id,
                credential.as_ref().map(|c| c.id.as_str()),
                &result,
            )
            .await?;

        if let Some(credential) = &credential {
            let (status, verified_at, last_error) = if result.success {
                (
                    CredentialRefStatus::Valid,
                    Some(current_timestamp_iso()),
                    None,
                )
            } else {
                (
                    CredentialRefStatus::Invalid,
                    None,
                    result.error_code.clone(),
                )
            };
            self.repo
                .update_credential_status(
                    credential.id.as_str(),
                    status,
                    verified_at.as_deref(),
                    last_error.as_deref(),
                )
                .await?;
        }

        self.write_audit(
            ActorType::User,
            "provider.test",
            &provider.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "provider_code": provider.provider_code,
                "success": result.success,
                "error_code": result.error_code,
            })),
            trace,
        )
        .await?;
        Ok(result)
    }

    // -----------------------------------------------------------------------
    // 内部辅助
    // -----------------------------------------------------------------------

    async fn write_audit(
        &self,
        actor: ActorType,
        action: &str,
        resource_id: &str,
        status: OperationStatus,
        snapshot: Option<serde_json::Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let entry = AuditEntry::new(actor, action, "ai_provider", status, None, snapshot)
            .with_resource_id(resource_id)
            .with_trace_id(trace.as_str());
        self.audit.record(entry).await
    }
}

/// 将凭据存储后端错误映射为统一信封（不含密钥与完整引用）。
fn map_credential_err(e: CredentialError, trace: &TraceId) -> AppError {
    match e {
        CredentialError::NotFound => AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()),
        CredentialError::InvalidReference => {
            AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone())
        }
        CredentialError::Unavailable { .. } => {
            AppError::from_code(ErrorCode::CREDENTIAL_NOT_CONFIGURED, trace.clone())
        }
        CredentialError::Backend { .. } => {
            AppError::from_code(ErrorCode::INTERNAL_ERROR, trace.clone())
        }
    }
}
