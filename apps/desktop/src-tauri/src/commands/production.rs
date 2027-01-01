//! 制作域 IPC 命令（docs/17 §5.3：production_record_list / production_record_create /
//! production_version_create；本卡补齐记录详情 / 更新命令，命名与冻结表不冲突）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、
//! 校验与错误码由服务层返回，错误统一走 [`AppError`] 信封。

use application::{CreateProductionInput, NewProductionVersionInput, UpdateProductionRecordInput};
use domain::production::{ProductionRecord, ProductionRecordListQuery, ProductionVersion};
use serde::Deserialize;
use shared::error::AppError;
use shared::pagination::{PageRequest, PageResult, SortOrder};
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_production_handles;

/// i64 落库值收敛到前端安全的 i32；越界回退为最大值（与既有命令层口径一致）。
fn i32_bound(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 制作版本 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ProductionVersionDto {
    pub id: String,
    pub production_record_id: String,
    pub asset_id: String,
    pub version_number: i32,
    pub version_type: String,
    pub change_summary: Option<String>,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 制作记录 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ProductionRecordDto {
    pub id: String,
    pub project_id: String,
    pub production_type: String,
    pub production_status: String,
    pub shooting_date: Option<String>,
    pub location: Option<String>,
    pub needs_retake: bool,
    pub duration_ms: Option<i32>,
    pub cost_minor: Option<i32>,
    pub currency_code: Option<String>,
    pub notes: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 制作记录详情 DTO（记录 + 版本列表，版本号升序）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ProductionRecordDetailDto {
    pub record: ProductionRecordDto,
    pub versions: Vec<ProductionVersionDto>,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建制作记录入参（成本以最小货币单位整数传入）。
#[derive(Debug, Deserialize, Type)]
pub struct CreateProductionPayload {
    pub project_id: String,
    pub production_type: String,
    pub production_status: Option<String>,
    pub shooting_date: Option<String>,
    pub location: Option<String>,
    pub needs_retake: Option<bool>,
    pub duration_ms: Option<i32>,
    pub cost_minor: Option<i32>,
    pub currency_code: Option<String>,
    pub notes: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_by: Option<String>,
}

/// 制作记录更新入参；`Option<Option<T>>` 区分“未传”与“置空”。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateProductionRecordPayload {
    pub id: String,
    pub production_status: Option<String>,
    pub shooting_date: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub needs_retake: Option<bool>,
    pub duration_ms: Option<Option<i32>>,
    pub cost_minor: Option<Option<i32>>,
    pub currency_code: Option<Option<String>>,
    pub notes: Option<Option<String>>,
    pub started_at: Option<Option<String>>,
    pub completed_at: Option<Option<String>>,
}

/// 追加制作版本入参（可选基于历史版本恢复）。
#[derive(Debug, Deserialize, Type)]
pub struct NewProductionVersionPayload {
    pub production_record_id: String,
    pub asset_id: String,
    pub version_type: String,
    pub change_summary: Option<String>,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
}

/// 制作记录列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListProductionQuery {
    pub project_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

/// 分页查询制作记录（可按项目过滤；更新时间倒序）。
#[tauri::command]
pub async fn production_record_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListProductionQuery,
) -> Result<PageResult<ProductionRecordDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_production_handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .production
        .list(
            &ProductionRecordListQuery {
                project_id: query.project_id,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result.items.into_iter().map(record_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按记录 id 读取制作记录详情（含版本，版本号升序）。
#[tauri::command]
pub async fn production_record_get(
    state: tauri::State<'_, crate::state::AppState>,
    record_id: String,
) -> Result<ProductionRecordDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_production_handles(&state, &trace)?;
    let (record, versions) = handles.production.get_detail(&record_id, &trace).await?;
    Ok(detail_dto(record, versions))
}

/// 创建制作记录（项目必须存在；成本以最小货币单位整数保存）。
#[tauri::command]
pub async fn production_record_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateProductionPayload,
) -> Result<ProductionRecordDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_production_handles(&state, &trace)?;
    let record = handles
        .production
        .create(
            CreateProductionInput {
                project_id: payload.project_id,
                production_type: payload.production_type,
                production_status: payload.production_status,
                shooting_date: payload.shooting_date,
                location: payload.location,
                needs_retake: payload.needs_retake,
                duration_ms: payload.duration_ms.map(i64::from),
                cost_minor: payload.cost_minor.map(i64::from),
                currency_code: payload.currency_code,
                notes: payload.notes,
                started_at: payload.started_at,
                completed_at: payload.completed_at,
                created_by: payload.created_by,
            },
            &trace,
        )
        .await?;
    let (_, versions) = handles.production.get_detail(&record.id, &trace).await?;
    Ok(detail_dto(record, versions))
}

/// 更新制作记录可变字段（状态按状态机校验，成本 / 耗时非负）。
#[tauri::command]
pub async fn production_record_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateProductionRecordPayload,
) -> Result<ProductionRecordDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_production_handles(&state, &trace)?;
    let record = handles
        .production
        .update_record(
            UpdateProductionRecordInput {
                id: payload.id,
                production_status: payload.production_status,
                shooting_date: payload.shooting_date,
                location: payload.location,
                needs_retake: payload.needs_retake,
                duration_ms: payload.duration_ms.map(|inner| inner.map(i64::from)),
                cost_minor: payload.cost_minor.map(|inner| inner.map(i64::from)),
                currency_code: payload.currency_code,
                notes: payload.notes,
                started_at: payload.started_at,
                completed_at: payload.completed_at,
            },
            &trace,
        )
        .await?;
    Ok(record_dto(record))
}

/// 追加制作版本（可选基于历史版本恢复；历史版本不覆盖，记录恢复来源）。
#[tauri::command]
pub async fn production_version_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: NewProductionVersionPayload,
) -> Result<ProductionVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_production_handles(&state, &trace)?;
    let version = handles
        .production
        .create_version(
            NewProductionVersionInput {
                production_record_id: payload.production_record_id,
                asset_id: payload.asset_id,
                version_type: payload.version_type,
                change_summary: payload.change_summary,
                restored_from_version_id: payload.restored_from_version_id,
                created_by: payload.created_by,
            },
            &trace,
        )
        .await?;
    Ok(version_dto(version))
}

// ---------------------------------------------------------------------------
// DTO 组装
// ---------------------------------------------------------------------------

fn detail_dto(
    record: ProductionRecord,
    versions: Vec<ProductionVersion>,
) -> ProductionRecordDetailDto {
    ProductionRecordDetailDto {
        record: record_dto(record),
        versions: versions.into_iter().map(version_dto).collect(),
    }
}

fn record_dto(record: ProductionRecord) -> ProductionRecordDto {
    ProductionRecordDto {
        id: record.id,
        project_id: record.project_id,
        production_type: record.production_type.as_str().to_owned(),
        production_status: record.production_status.as_str().to_owned(),
        shooting_date: record.shooting_date,
        location: record.location,
        needs_retake: record.needs_retake,
        duration_ms: record.duration_ms.map(i32_bound),
        cost_minor: record.cost_minor.map(i32_bound),
        currency_code: record.currency_code,
        notes: record.notes,
        started_at: record.started_at,
        completed_at: record.completed_at,
        created_by: record.created_by,
        created_at: record.created_at,
        updated_at: record.updated_at,
    }
}

fn version_dto(version: ProductionVersion) -> ProductionVersionDto {
    ProductionVersionDto {
        id: version.id,
        production_record_id: version.production_record_id,
        asset_id: version.asset_id,
        version_number: i32_bound(version.version_number),
        version_type: version.version_type.as_str().to_owned(),
        change_summary: version.change_summary,
        restored_from_version_id: version.restored_from_version_id,
        created_by: version.created_by,
        created_at: version.created_at,
    }
}
