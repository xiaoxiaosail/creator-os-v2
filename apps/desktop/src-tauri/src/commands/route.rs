//! 模型路由 IPC 命令（docs/17 §5.5 冻结命令；docs/08 §7）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、
//! 校验与错误码由服务层返回。本卡只暴露冻结名 `ai_route_list / ai_route_create /
//! ai_route_update / ai_route_set_default`；无冻结名的能力（删除、解析触发等）不暴露。

use application::{CreateRouteInput, UpdateRouteInput};
use domain::route::ModelRouteRecord;
use serde::{Deserialize, Serialize};
use shared::error::AppError;
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_route_handles;
use crate::AppState;

/// i64 落库值收敛到前端安全的 i32；越界回退为最大值（与既有命令层口径一致）。
fn i32_bound(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// 路由 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct RouteDto {
    pub id: String,
    pub route_code: String,
    pub task_type: String,
    pub purpose: String,
    pub provider_id: String,
    pub model_id: String,
    pub priority: i32,
    pub is_default: bool,
    pub route_config_json: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<ModelRouteRecord> for RouteDto {
    fn from(record: ModelRouteRecord) -> Self {
        Self {
            id: record.id,
            route_code: record.route_code,
            task_type: record.task_type,
            purpose: record.purpose,
            provider_id: record.provider_id,
            model_id: record.model_id,
            priority: i32_bound(record.priority),
            is_default: record.is_default,
            route_config_json: record.route_config_json,
            status: record.status.as_str().to_owned(),
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

/// 新建路由入参。
#[derive(Debug, Clone, Deserialize, Type)]
pub struct CreateRoutePayload {
    pub route_code: String,
    pub task_type: String,
    pub purpose: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    pub priority: i32,
    pub is_default: bool,
    pub route_config_json: Option<String>,
    pub status: Option<String>,
}

/// 更新路由入参；`None` 不改动；`Some(None)` 显式置空可空字段。
#[derive(Debug, Clone, Deserialize, Type)]
pub struct UpdateRoutePayload {
    pub purpose: Option<Option<String>>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub priority: Option<i32>,
    pub is_default: Option<bool>,
    pub route_config_json: Option<Option<String>>,
    pub status: Option<String>,
}

/// 列出全部路由。
#[tauri::command]
pub async fn ai_route_list(state: tauri::State<'_, AppState>) -> Result<Vec<RouteDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_route_handles(&state, &trace)?;
    let records = handles.route.list_routes(&trace).await?;
    Ok(records.into_iter().map(RouteDto::from).collect())
}

/// 新建路由。
#[tauri::command]
pub async fn ai_route_create(
    state: tauri::State<'_, AppState>,
    payload: CreateRoutePayload,
) -> Result<RouteDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_route_handles(&state, &trace)?;
    let input = CreateRouteInput {
        route_code: payload.route_code,
        task_type: payload.task_type,
        purpose: payload.purpose,
        provider_id: payload.provider_id,
        model_id: payload.model_id,
        priority: i64::from(payload.priority),
        is_default: payload.is_default,
        route_config_json: payload.route_config_json,
        status: payload.status,
    };
    let record = handles.route.create_route(input, &trace).await?;
    Ok(RouteDto::from(record))
}

/// 更新路由。
#[tauri::command]
pub async fn ai_route_update(
    state: tauri::State<'_, AppState>,
    id: String,
    payload: UpdateRoutePayload,
) -> Result<RouteDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_route_handles(&state, &trace)?;
    let input = UpdateRouteInput {
        purpose: payload.purpose,
        provider_id: payload.provider_id,
        model_id: payload.model_id,
        priority: payload.priority.map(i64::from),
        is_default: payload.is_default,
        route_config_json: payload.route_config_json,
        status: payload.status,
    };
    let record = handles.route.update_route(&id, input, &trace).await?;
    Ok(RouteDto::from(record))
}

/// 把指定路由置为其任务用途的有效默认路由。
#[tauri::command]
pub async fn ai_route_set_default(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<RouteDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_route_handles(&state, &trace)?;
    let record = handles.route.set_default(&id, &trace).await?;
    Ok(RouteDto::from(record))
}
