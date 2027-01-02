//! Provider / 模型目录 / 凭据引用 IPC 命令（docs/17 §5.5、§8.2；docs/08 §3、§4、§6）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、
//! 校验与错误码由服务层返回。凭据相关命令的 secret 只在内存单向传递，永不回读、
//! 不进日志 / 事件 / 审计；凭据查询只返回掩码引用与配置状态。

use application::{
    CreateModelInput, CreateProviderInput, SetCredentialInput, UpdateModelInput,
    UpdateProviderInput,
};
use domain::port::{CredentialReference, SecretValue};
use domain::provider::{
    CredentialRefRecord, HealthCheckResult, ProviderModelRecord, ProviderRecord,
};
use serde::{Deserialize, Serialize};
use shared::error::AppError;
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_provider_handles;
use crate::AppState;

/// i64 落库值收敛到前端安全的 i32；越界回退为最大值（与既有命令层口径一致）。
fn i32_bound(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Provider DTO（不含密钥与完整凭据引用）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProviderDto {
    pub id: String,
    pub provider_code: String,
    pub provider_name: String,
    pub provider_type: String,
    pub api_base_url: String,
    pub protocol_type: String,
    pub status: String,
    pub default_credential_ref_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<ProviderRecord> for ProviderDto {
    fn from(record: ProviderRecord) -> Self {
        Self {
            id: record.id,
            provider_code: record.provider_code,
            provider_name: record.provider_name,
            provider_type: record.provider_type.as_str().to_owned(),
            api_base_url: record.api_base_url,
            protocol_type: record.protocol_type,
            status: record.status.as_str().to_owned(),
            default_credential_ref_id: record.default_credential_ref_id,
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

/// 模型目录条目 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ModelDto {
    pub id: String,
    pub provider_id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_type: String,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i32>,
    pub max_output_tokens: Option<i32>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub pricing_updated_at: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<ProviderModelRecord> for ModelDto {
    fn from(record: ProviderModelRecord) -> Self {
        Self {
            id: record.id,
            provider_id: record.provider_id,
            model_code: record.model_code,
            model_name: record.model_name,
            model_type: record.model_type.as_str().to_owned(),
            supported_capabilities_json: record.supported_capabilities_json,
            context_window: record.context_window.map(i32_bound),
            max_output_tokens: record.max_output_tokens.map(i32_bound),
            input_price_per_million: record.input_price_per_million,
            output_price_per_million: record.output_price_per_million,
            cached_input_price_per_million: record.cached_input_price_per_million,
            currency_code: record.currency_code,
            pricing_unit: record.pricing_unit,
            pricing_updated_at: record.pricing_updated_at,
            model_metadata_json: record.model_metadata_json,
            status: record.status.as_str().to_owned(),
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

/// 凭据引用 DTO（`secure_storage_ref` 仅返回掩码形式）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct CredentialDto {
    pub id: String,
    pub provider_id: String,
    pub credential_name: String,
    pub secure_storage_type: String,
    pub secure_storage_ref: String,
    pub credential_status: String,
    pub last_verified_at: Option<String>,
    pub last_error_code: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<CredentialRefRecord> for CredentialDto {
    fn from(record: CredentialRefRecord) -> Self {
        let masked = CredentialReference::new(&record.secure_storage_ref)
            .map(|r| r.masked())
            .unwrap_or_else(|_| "***".to_owned());
        Self {
            id: record.id,
            provider_id: record.provider_id,
            credential_name: record.credential_name,
            secure_storage_type: record.secure_storage_type,
            secure_storage_ref: masked,
            credential_status: record.credential_status.as_str().to_owned(),
            last_verified_at: record.last_verified_at,
            last_error_code: record.last_error_code,
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

/// 连接测试结果 DTO（不含密钥、认证头与完整堆栈）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct HealthCheckDto {
    pub success: bool,
    pub latency_ms: Option<i32>,
    pub error_code: Option<String>,
    pub safe_detail: Option<String>,
}

impl From<HealthCheckResult> for HealthCheckDto {
    fn from(result: HealthCheckResult) -> Self {
        Self {
            success: result.success,
            latency_ms: result.latency_ms.map(i32_bound),
            error_code: result.error_code,
            safe_detail: result.safe_detail,
        }
    }
}

/// 新建 Provider 入参。
#[derive(Debug, Clone, Deserialize, Type)]
pub struct CreateProviderPayload {
    pub provider_code: String,
    pub provider_name: String,
    pub provider_type: String,
    pub api_base_url: String,
    pub protocol_type: String,
    pub default_credential_ref_id: Option<String>,
}

/// 更新 Provider 入参。
#[derive(Debug, Clone, Deserialize, Type)]
pub struct UpdateProviderPayload {
    pub provider_name: Option<String>,
    pub api_base_url: Option<String>,
    pub protocol_type: Option<String>,
    pub status: Option<String>,
    pub default_credential_ref_id: Option<Option<String>>,
}

/// 新建模型目录入参。
#[derive(Debug, Clone, Deserialize, Type)]
pub struct CreateModelPayload {
    pub provider_id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_type: String,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i32>,
    pub max_output_tokens: Option<i32>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: String,
}

/// 更新模型目录入参。
#[derive(Debug, Clone, Deserialize, Type)]
pub struct UpdateModelPayload {
    pub model_name: Option<String>,
    pub model_type: Option<String>,
    pub supported_capabilities_json: Option<String>,
    pub context_window: Option<i32>,
    pub max_output_tokens: Option<i32>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub cached_input_price_per_million: Option<f64>,
    pub currency_code: Option<String>,
    pub pricing_unit: Option<String>,
    pub model_metadata_json: Option<String>,
    pub status: Option<String>,
}

/// 写入凭据入参；`secret` 只在内存单向传递，不回读、不落库。
#[derive(Debug, Clone, Deserialize, Type)]
pub struct SetCredentialPayload {
    pub provider_id: String,
    pub credential_name: String,
    pub secure_storage_type: Option<String>,
    pub secret: String,
}

/// 列出全部 Provider。
#[tauri::command]
pub async fn ai_provider_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<ProviderDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let records = handles.provider.list_providers(&trace).await?;
    Ok(records.into_iter().map(ProviderDto::from).collect())
}

/// 新建 Provider。
#[tauri::command]
pub async fn ai_provider_create(
    state: tauri::State<'_, AppState>,
    payload: CreateProviderPayload,
) -> Result<ProviderDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let input = CreateProviderInput {
        provider_code: payload.provider_code,
        provider_name: payload.provider_name,
        provider_type: payload.provider_type,
        api_base_url: payload.api_base_url,
        protocol_type: payload.protocol_type,
        default_credential_ref_id: payload.default_credential_ref_id,
    };
    let record = handles.provider.create_provider(input, &trace).await?;
    Ok(ProviderDto::from(record))
}

/// 更新 Provider。
#[tauri::command]
pub async fn ai_provider_update(
    state: tauri::State<'_, AppState>,
    id: String,
    payload: UpdateProviderPayload,
) -> Result<ProviderDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let input = UpdateProviderInput {
        provider_name: payload.provider_name,
        api_base_url: payload.api_base_url,
        protocol_type: payload.protocol_type,
        status: payload.status,
        default_credential_ref_id: payload.default_credential_ref_id,
    };
    let record = handles.provider.update_provider(&id, input, &trace).await?;
    Ok(ProviderDto::from(record))
}

/// 连接测试（健康检查）。
#[tauri::command]
pub async fn ai_provider_test(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<HealthCheckDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let result = handles.provider.test_provider(&id, &trace).await?;
    Ok(HealthCheckDto::from(result))
}

/// 列出某 Provider 下的凭据引用（掩码状态）。
#[tauri::command]
pub async fn ai_credential_status(
    state: tauri::State<'_, AppState>,
    provider_id: String,
) -> Result<Vec<CredentialDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let records = handles
        .provider
        .list_credentials(&provider_id, &trace)
        .await?;
    Ok(records.into_iter().map(CredentialDto::from).collect())
}

/// 写入（或覆盖）凭据：密钥经安全存储端口单向写入，库内只留引用元数据。
#[tauri::command]
pub async fn ai_credential_set(
    state: tauri::State<'_, AppState>,
    payload: SetCredentialPayload,
) -> Result<CredentialDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let input = SetCredentialInput {
        provider_id: payload.provider_id,
        credential_name: payload.credential_name,
        secure_storage_type: payload.secure_storage_type,
    };
    let record = handles
        .provider
        .set_credential(input, SecretValue::from_string(payload.secret), &trace)
        .await?;
    Ok(CredentialDto::from(record))
}

/// 删除凭据引用（未被 Provider 设为默认凭据时允许）。
#[tauri::command]
pub async fn ai_credential_delete(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    handles.provider.delete_credential(&id, &trace).await
}

/// 列出某 Provider 下的模型目录。
#[tauri::command]
pub async fn ai_model_list(
    state: tauri::State<'_, AppState>,
    provider_id: String,
) -> Result<Vec<ModelDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let records = handles.provider.list_models(&provider_id, &trace).await?;
    Ok(records.into_iter().map(ModelDto::from).collect())
}

/// 新建模型目录条目。
#[tauri::command]
pub async fn ai_model_create(
    state: tauri::State<'_, AppState>,
    payload: CreateModelPayload,
) -> Result<ModelDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let input = CreateModelInput {
        provider_id: payload.provider_id,
        model_code: payload.model_code,
        model_name: payload.model_name,
        model_type: payload.model_type,
        supported_capabilities_json: payload.supported_capabilities_json,
        context_window: payload.context_window.map(i64::from),
        max_output_tokens: payload.max_output_tokens.map(i64::from),
        input_price_per_million: payload.input_price_per_million,
        output_price_per_million: payload.output_price_per_million,
        cached_input_price_per_million: payload.cached_input_price_per_million,
        currency_code: payload.currency_code,
        pricing_unit: payload.pricing_unit,
        model_metadata_json: payload.model_metadata_json,
        status: payload.status,
    };
    let record = handles.provider.create_model(input, &trace).await?;
    Ok(ModelDto::from(record))
}

/// 更新模型目录条目。
#[tauri::command]
pub async fn ai_model_update(
    state: tauri::State<'_, AppState>,
    id: String,
    payload: UpdateModelPayload,
) -> Result<ModelDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_provider_handles(&state, &trace)?;
    let input = UpdateModelInput {
        model_name: payload.model_name,
        model_type: payload.model_type,
        supported_capabilities_json: payload.supported_capabilities_json,
        context_window: payload.context_window.map(i64::from),
        max_output_tokens: payload.max_output_tokens.map(i64::from),
        input_price_per_million: payload.input_price_per_million,
        output_price_per_million: payload.output_price_per_million,
        cached_input_price_per_million: payload.cached_input_price_per_million,
        currency_code: payload.currency_code,
        pricing_unit: payload.pricing_unit,
        model_metadata_json: payload.model_metadata_json,
        status: payload.status,
    };
    let record = handles.provider.update_model(&id, input, &trace).await?;
    Ok(ModelDto::from(record))
}
