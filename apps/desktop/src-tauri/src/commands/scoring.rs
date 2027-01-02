//! 评分域 IPC 命令（docs/17 §5.4：模型 / 版本 / 运行）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、权重
//! 校验、总分口径与错误码由服务层返回，错误统一走 [`AppError`] 信封。
//!
//! 本卡只暴露 docs/17 冻结清单内命令；`scoring_model_version_disable`、
//! `scoring_model_experiment_create` 未在冻结清单中，对应仓储 / 服务能力已落地，命令
//! 不在本卡开放，提案在 feedback 申报 W0。

use application::{
    CreateModelVersionInput, CreateScoringModelInput, CreateScoringRunInput, ExecuteItemInput,
    ExecuteScoringRunInput, ScoringRunDetail, ScoringService, ScoringVersionDetail,
    VersionDimensionInput,
};
use domain::scoring::{ScoringModelRecord, ScoringRunRecord};
use serde::Deserialize;
use shared::error::AppError;
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_scoring_handles;

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 评分模型 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScoringModelDto {
    pub id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_category: String,
    pub description: Option<String>,
    pub applicable_scope: Option<String>,
    pub status: String,
    pub created_at: String,
}

/// 模型版本维度配置 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct VersionDimensionDto {
    pub dimension_id: String,
    pub weight: f64,
    pub scoring_method: String,
    pub evaluation_rules_json: Option<String>,
    pub sort_order: i32,
}

/// 评分模型版本 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScoringModelVersionDto {
    pub id: String,
    pub scoring_model_id: String,
    pub version_number: i32,
    pub version_status: String,
    pub effective_from: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
    pub dimensions: Vec<VersionDimensionDto>,
}

/// 评分明细 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScoringItemDto {
    pub id: String,
    pub dimension_id: String,
    pub score: f64,
    pub weight: f64,
    pub weighted_score: Option<f64>,
    pub explanation: Option<String>,
    pub confidence_level: Option<String>,
    pub improvement_suggestion: Option<String>,
}

/// 评分 ↔ 证据关联 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScoringEvidenceLinkDto {
    pub id: String,
    pub scoring_item_id: String,
    pub evidence_id: String,
    pub relevance_note: Option<String>,
}

/// 评分运行 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScoringRunDto {
    pub id: String,
    pub project_id: String,
    pub target_type: String,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub model_version_id: String,
    pub total_score: Option<f64>,
    pub evaluation_status: String,
    pub evidence_coverage: Option<f64>,
    pub scoring_method: String,
    pub scored_by: Option<String>,
    pub source_run_id: Option<String>,
    pub created_at: String,
}

/// 评分运行明细 DTO（运行 + 明细 + 证据关联）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScoringRunDetailDto {
    pub run: ScoringRunDto,
    pub items: Vec<ScoringItemDto>,
    pub links: Vec<ScoringEvidenceLinkDto>,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建评分模型入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateScoringModelPayload {
    pub model_code: String,
    pub model_name: String,
    pub model_category: String,
    pub description: Option<String>,
    pub applicable_scope: Option<String>,
    pub created_by: Option<String>,
}

/// 模型版本维度配置入参。
#[derive(Debug, Deserialize, Type)]
pub struct VersionDimensionPayload {
    pub dimension_code: String,
    pub dimension_name: String,
    pub weight: f64,
    pub scoring_method: String,
    pub evaluation_rules_json: Option<String>,
    pub sort_order: Option<i32>,
}

/// 创建模型版本入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateModelVersionPayload {
    pub scoring_model_id: String,
    pub dimensions: Vec<VersionDimensionPayload>,
    pub created_by: Option<String>,
}

/// 创建评分运行入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateScoringRunPayload {
    pub project_id: String,
    pub target_type: String,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub model_version_id: String,
    pub scoring_method: String,
    pub scored_by: Option<String>,
    pub source_run_id: Option<String>,
}

/// 执行评分明细入参。
#[derive(Debug, Deserialize, Type)]
pub struct ExecuteItemPayload {
    pub dimension_code: String,
    pub score: f64,
    pub explanation: Option<String>,
    pub confidence_level: Option<String>,
    pub improvement_suggestion: Option<String>,
    pub evidence_ids: Option<Vec<String>>,
}

/// 执行评分运行入参。
#[derive(Debug, Deserialize, Type)]
pub struct ExecuteScoringRunPayload {
    pub run_id: String,
    pub items: Vec<ExecuteItemPayload>,
}

/// 评分运行列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListScoringRunsQuery {
    pub project_id: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
}

/// 两次评分比较入参。
#[derive(Debug, Deserialize, Type)]
pub struct CompareRunsPayload {
    pub left_run_id: String,
    pub right_run_id: String,
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

/// 列出全部评分模型。
#[tauri::command]
pub async fn scoring_model_list(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<Vec<ScoringModelDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let models = handles.service.list_models(&trace).await?;
    Ok(models.into_iter().map(model_dto).collect())
}

/// 创建评分模型（草稿）。
#[tauri::command]
pub async fn scoring_model_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateScoringModelPayload,
) -> Result<ScoringModelDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let model = handles
        .service
        .create_model(
            CreateScoringModelInput {
                model_code: payload.model_code,
                model_name: payload.model_name,
                model_category: payload.model_category,
                description: payload.description,
                applicable_scope: payload.applicable_scope,
                created_by: payload.created_by,
            },
            &trace,
        )
        .await?;
    Ok(model_dto(model))
}

/// 创建模型版本（含维度、权重与评分标准；权重和必须为 1）。
#[tauri::command]
pub async fn scoring_model_version_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateModelVersionPayload,
) -> Result<ScoringModelVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let dimensions = payload
        .dimensions
        .into_iter()
        .map(|dim| VersionDimensionInput {
            dimension_code: dim.dimension_code,
            dimension_name: dim.dimension_name,
            weight: dim.weight,
            scoring_method: dim.scoring_method,
            evaluation_rules_json: dim.evaluation_rules_json,
            sort_order: dim.sort_order.unwrap_or(0),
        })
        .collect();
    let version = handles
        .service
        .create_version(
            CreateModelVersionInput {
                scoring_model_id: payload.scoring_model_id,
                dimensions,
                created_by: payload.created_by,
            },
            &trace,
        )
        .await?;
    let detail = handles
        .service
        .get_version_detail(&version.id, &trace)
        .await?;
    Ok(version_dto(detail))
}

/// 启用模型版本（校验权重和与维度标准；同模型旧启用版本停用）。
#[tauri::command]
pub async fn scoring_model_version_enable(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ScoringModelVersionPayload,
) -> Result<ScoringModelVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let version = handles
        .service
        .enable_version(&payload.version_id, &trace)
        .await?;
    let detail = handles
        .service
        .get_version_detail(&version.id, &trace)
        .await?;
    Ok(version_dto(detail))
}

/// 创建评分运行（绑定对象版本与模型版本，状态 `pending`）。
#[tauri::command]
pub async fn scoring_run_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateScoringRunPayload,
) -> Result<ScoringRunDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let run = handles
        .service
        .create_run(
            CreateScoringRunInput {
                project_id: payload.project_id,
                target_type: payload.target_type,
                target_id: payload.target_id,
                target_version_id: payload.target_version_id,
                model_version_id: payload.model_version_id,
                scoring_method: payload.scoring_method,
                scored_by: payload.scored_by,
                source_run_id: payload.source_run_id,
            },
            &trace,
        )
        .await?;
    Ok(run_dto(run))
}

/// 执行评分（服务端计算加权分与总分；缺失维度总分 NULL）。
#[tauri::command]
pub async fn scoring_run_execute(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ExecuteScoringRunPayload,
) -> Result<ScoringRunDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let items = payload
        .items
        .into_iter()
        .map(|item| ExecuteItemInput {
            dimension_code: item.dimension_code,
            score: item.score,
            explanation: item.explanation,
            confidence_level: item.confidence_level,
            improvement_suggestion: item.improvement_suggestion,
            evidence_ids: item.evidence_ids.unwrap_or_default(),
        })
        .collect();
    let detail = handles
        .service
        .execute_run(
            ExecuteScoringRunInput {
                run_id: payload.run_id,
                items,
            },
            &trace,
        )
        .await?;
    Ok(run_detail_dto(detail))
}

/// 按 ID 读取评分运行明细。
#[tauri::command]
pub async fn scoring_run_get(
    state: tauri::State<'_, crate::state::AppState>,
    payload: GetRunPayload,
) -> Result<ScoringRunDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let detail = handles.service.get_run(&payload.run_id, &trace).await?;
    Ok(run_detail_dto(detail))
}

/// 按项目（可空对象类型 / 对象 ID 过滤）列出评分运行，最新在前。
#[tauri::command]
pub async fn scoring_run_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListScoringRunsQuery,
) -> Result<Vec<ScoringRunDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let runs = handles
        .service
        .list_runs(
            &query.project_id,
            query.target_type.as_deref(),
            query.target_id.as_deref(),
            &trace,
        )
        .await?;
    Ok(runs.into_iter().map(run_dto).collect())
}

/// 比较同一对象两次评分（不同模型版本或不同时间）。
#[tauri::command]
pub async fn scoring_run_compare(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CompareRunsPayload,
) -> Result<CompareRunsDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_scoring_handles(&state, &trace)?;
    let (left, right) = handles
        .service
        .compare(&payload.left_run_id, &payload.right_run_id, &trace)
        .await?;
    Ok(CompareRunsDto {
        left: run_detail_dto(left),
        right: run_detail_dto(right),
    })
}

// ---------------------------------------------------------------------------
// 内部 DTO 辅助
// ---------------------------------------------------------------------------

/// 启用命令入参。
#[derive(Debug, Deserialize, Type)]
pub struct ScoringModelVersionPayload {
    pub version_id: String,
}

/// 按 ID 读取命令入参。
#[derive(Debug, Deserialize, Type)]
pub struct GetRunPayload {
    pub run_id: String,
}

/// 两次评分比较结果 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct CompareRunsDto {
    pub left: ScoringRunDetailDto,
    pub right: ScoringRunDetailDto,
}

fn model_dto(model: ScoringModelRecord) -> ScoringModelDto {
    ScoringModelDto {
        id: model.id,
        model_code: model.model_code,
        model_name: model.model_name,
        model_category: model.model_category.as_str().to_owned(),
        description: model.description,
        applicable_scope: model.applicable_scope,
        status: model.status.as_str().to_owned(),
        created_at: model.created_at,
    }
}

fn version_dto(detail: ScoringVersionDetail) -> ScoringModelVersionDto {
    ScoringModelVersionDto {
        id: detail.version.id,
        scoring_model_id: detail.version.scoring_model_id,
        version_number: detail.version.version_number,
        version_status: detail.version.version_status.as_str().to_owned(),
        effective_from: detail.version.effective_from,
        created_by: detail.version.created_by,
        created_at: detail.version.created_at,
        dimensions: detail
            .dimensions
            .into_iter()
            .map(|dim| VersionDimensionDto {
                dimension_id: dim.dimension_id,
                weight: dim.weight,
                scoring_method: dim.scoring_method.as_str().to_owned(),
                evaluation_rules_json: dim.evaluation_rules_json,
                sort_order: dim.sort_order,
            })
            .collect(),
    }
}

fn run_dto(run: ScoringRunRecord) -> ScoringRunDto {
    ScoringRunDto {
        id: run.id,
        project_id: run.project_id,
        target_type: run.target_type.as_str().to_owned(),
        target_id: run.target_id,
        target_version_id: run.target_version_id,
        model_version_id: run.model_version_id,
        total_score: run.total_score,
        evaluation_status: run.evaluation_status.as_str().to_owned(),
        evidence_coverage: run.evidence_coverage,
        scoring_method: run.scoring_method.as_str().to_owned(),
        scored_by: run.scored_by,
        source_run_id: run.source_run_id,
        created_at: run.created_at,
    }
}

fn run_detail_dto(detail: ScoringRunDetail) -> ScoringRunDetailDto {
    let run = run_dto(detail.run);
    let items = detail
        .items
        .into_iter()
        .map(|item| ScoringItemDto {
            id: item.id,
            dimension_id: item.dimension_id,
            score: item.score,
            weight: item.weight,
            weighted_score: item.weighted_score,
            explanation: item.explanation,
            confidence_level: item.confidence_level.map(|level| level.as_str().to_owned()),
            improvement_suggestion: item.improvement_suggestion,
        })
        .collect();
    let links = detail
        .links
        .into_iter()
        .map(|link| ScoringEvidenceLinkDto {
            id: link.id,
            scoring_item_id: link.scoring_item_id,
            evidence_id: link.evidence_id,
            relevance_note: link.relevance_note,
        })
        .collect();
    ScoringRunDetailDto { run, items, links }
}
