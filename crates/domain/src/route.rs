//! 模型路由与运行快照领域模型、四步解析规则与仓储端口（docs/08 §7；docs/04 V1.2.5 `ai_model_routes`）。
//!
//! 分层约束（docs/06 §5.1）：本模块不出现 SQL、sqlx、tokio、tauri、reqwest；
//! 四步解析顺序、默认路由唯一性口径、快照构建与能力匹配均为纯领域逻辑。仓储适配器在
//! `infra-sqlite`，应用编排见 `application::route_service`。
//!
//! 安全红线：本模块不接触 API Key；凭据只引用 `provider.default_credential_ref_id`，
//! 不在提示词 / 日志 / 事件 / 响应 / 错误信息中出现密钥本体。

use std::future::Future;

use serde::Serialize;
use serde_json::{json, Value};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::provider::{ProviderModelRecord, ProviderRecord};

/// 任务类型合法集（docs/08 §7.2）；新增 task_type 必须先更新文档，再在配置与校验中启用。
pub const ALLOWED_TASK_TYPES: &[&str] = &[
    "deep_research",
    "copywriting",
    "copy_revision",
    "storyboard_analysis",
    "content_scoring",
    "prediction_explanation",
    "review_analysis",
    "data_analysis",
];

/// 路由生命周期状态（docs/08 §7.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteStatus {
    Enabled,
    Disabled,
}

impl RouteStatus {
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

/// 路由来源（docs/08 §7.5、§7.6）：手动覆盖 / 任务用途默认 / 全局默认。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteSource {
    /// 用户本次显式指定模型，只作用于本次任务，不改路由配置。
    ManualOverride,
    /// 命中 task_type（+purpose）的有效默认路由。
    DefaultRoute,
    /// 命中全局默认路由（task_type 与 purpose 均为空）。
    GlobalDefault,
}

impl RouteSource {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ManualOverride => "manual_override",
            Self::DefaultRoute => "default_route",
            Self::GlobalDefault => "global_default",
        }
    }
}

/// 路由持久化记录（docs/08 §7.1、docs/04 V1.2.5 `ai_model_routes`）。
#[derive(Debug, Clone, Serialize)]
pub struct ModelRouteRecord {
    pub id: String,
    pub route_code: String,
    pub task_type: String,
    pub purpose: String,
    pub provider_id: String,
    pub model_id: String,
    pub priority: i64,
    pub is_default: bool,
    pub route_config_json: Option<String>,
    pub status: RouteStatus,
    pub created_at: String,
    pub updated_at: String,
}

/// 新建路由命令。
#[derive(Debug, Clone)]
pub struct NewRoute {
    pub id: String,
    pub route_code: String,
    pub task_type: String,
    pub purpose: String,
    pub provider_id: String,
    pub model_id: String,
    pub priority: i64,
    pub is_default: bool,
    pub route_config_json: Option<String>,
    pub status: RouteStatus,
}

/// 更新路由命令；`None` 不改动；`Some(None)` 显式置空可空字段。
#[derive(Debug, Clone)]
pub struct UpdateRoute {
    pub purpose: Option<Option<String>>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub priority: Option<i64>,
    pub is_default: Option<bool>,
    pub route_config_json: Option<Option<String>>,
    pub status: Option<RouteStatus>,
}

/// 路由解析后的运行参数（来自 `route_config_json`；缺省保持 `None`，不填 0）。
#[derive(Debug, Clone, Default, Serialize)]
pub struct RouteParameters {
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub max_output_tokens: Option<i64>,
    pub timeout_ms: Option<i64>,
}

/// 解析结果：一次任务执行实际使用的 Provider / Model 与来源（docs/08 §7.3）。
#[derive(Debug, Clone, Serialize)]
pub struct ResolvedRoute {
    /// 命中的路由编码；手动覆盖无路由记录时为 `None`。
    pub route_code: Option<String>,
    pub route_source: RouteSource,
    pub provider: ProviderRecord,
    pub model: ProviderModelRecord,
    pub credential_ref_id: Option<String>,
    pub parameters: RouteParameters,
}

/// 归一化用途：去首尾空白；空串 / `None` 统一为空串（docs/08 §7.4 空 purpose 视为空串）。
pub fn normalize_purpose(raw: Option<&str>) -> String {
    raw.map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// 校验路由编码：小写 snake_case（`[a-z][a-z0-9_]*`）。
pub fn validate_route_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

fn validation_error() -> AppError {
    AppError::from_code(ErrorCode::VALIDATION_FAILED, TraceId::generate())
}

/// 解析路由配置 JSON（docs/08 §5.2、§7.1）：只提取统一请求模型内已定义的参数；
/// 非对象 / 非法 JSON 返回 `VALIDATION_FAILED`。未知字段不在此拒绝，由调用方按协议裁剪。
pub fn parse_route_config(raw: Option<&str>) -> Result<RouteParameters, AppError> {
    let Some(text) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(RouteParameters::default());
    };
    let value: Value = serde_json::from_str(text).map_err(|_| validation_error())?;
    let object = value.as_object().ok_or_else(validation_error)?;
    Ok(RouteParameters {
        temperature: object.get("temperature").and_then(Value::as_f64),
        top_p: object.get("top_p").and_then(Value::as_f64),
        max_output_tokens: object.get("max_output_tokens").and_then(Value::as_i64),
        timeout_ms: object.get("timeout_ms").and_then(Value::as_i64),
    })
}

/// 能力匹配（docs/08 §5.5）：模型 `supported_capabilities_json` 为字符串数组；
/// 缺少能力清单视为空集；必需能力全部包含才算满足。
pub fn model_supports_capabilities(model: &ProviderModelRecord, required: &[String]) -> bool {
    if required.is_empty() {
        return true;
    }
    let parsed: Vec<String> = model
        .supported_capabilities_json
        .as_deref()
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|value| value.as_array().cloned())
        .map(|array| {
            array
                .into_iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    required
        .iter()
        .all(|needle| parsed.iter().any(|capability| capability == needle))
}

/// 构建运行连接快照（docs/08 §7.6）：记录解析当时实际使用的服务商 / 模型 / 协议 /
/// 定价与参数；未知价格 / 参数保持 `null`，不填 0。快照一经写入即历史事实，不随后续
/// 路由配置回改。
pub fn build_connection_snapshot(resolved: &ResolvedRoute) -> Value {
    let provider = &resolved.provider;
    let model = &resolved.model;
    json!({
        "schema_version": "1.1",
        "channel": "direct_api",
        "provider_id": provider.id,
        "provider_code": provider.provider_code,
        "protocol_type": provider.protocol_type,
        "model_id": model.id,
        "model_code": model.model_code,
        "route_code": resolved.route_code,
        "route_source": resolved.route_source.as_str(),
        "credential_ref_id": resolved.credential_ref_id,
        "pricing": {
            "currency_code": model.currency_code,
            "pricing_unit": model.pricing_unit,
            "input_price_per_million": model.input_price_per_million,
            "output_price_per_million": model.output_price_per_million,
            "cached_input_price_per_million": model.cached_input_price_per_million,
            "pricing_updated_at": model.pricing_updated_at,
        },
        "parameters": {
            "temperature": resolved.parameters.temperature,
            "top_p": resolved.parameters.top_p,
            "max_output_tokens": resolved.parameters.max_output_tokens,
            "timeout_ms": resolved.parameters.timeout_ms,
        },
    })
}

/// 模型路由仓储端口（适配器在 `infra-sqlite` 实现）。
pub trait ModelRouteRepository: Send + Sync {
    /// 列出全部路由（按优先级降序、路由编码升序）。
    fn list_routes(&self) -> impl Future<Output = Result<Vec<ModelRouteRecord>, AppError>> + Send;

    /// 按主键读取路由；不存在返回 `Ok(None)`。
    fn find_route(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<ModelRouteRecord>, AppError>> + Send;

    /// 按编码读取路由；不存在返回 `Ok(None)`。
    fn find_route_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<ModelRouteRecord>, AppError>> + Send;

    /// 新建路由。
    fn create_route(
        &self,
        cmd: NewRoute,
    ) -> impl Future<Output = Result<ModelRouteRecord, AppError>> + Send;

    /// 更新路由。
    fn update_route(
        &self,
        id: &str,
        cmd: UpdateRoute,
    ) -> impl Future<Output = Result<ModelRouteRecord, AppError>> + Send;

    /// 同事务内取消该 `task_type + purpose` 下既有有效默认，再把指定路由置为默认；
    /// 失败整体回滚（docs/08 §7.4）。
    fn set_default(
        &self,
        task_type: &str,
        purpose: &str,
        route_id: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 读取某 `task_type + purpose` 的有效默认路由（`is_default=true` 且 enabled）。
    fn find_default(
        &self,
        task_type: &str,
        purpose: &str,
    ) -> impl Future<Output = Result<Option<ModelRouteRecord>, AppError>> + Send;

    /// 把解析快照绑定到既有 run；仅在快照为空时写入，历史快照不被回改（docs/08 §7.6、§7.7）。
    fn attach_run_snapshot(
        &self,
        run_id: &str,
        snapshot_json: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;
}
