//! 创作实验域 IPC 命令（docs/17 §5.4：实验列表 / 详情 / 创建 / 更新 / 结果记录）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、口径与
//! 错误码由服务层返回，错误统一走 [`AppError`] 信封。
//!
//! 本卡只暴露 docs/17 冻结清单内命令；参与项目挂接、指标 / 结果列表等子资源能力已在服务侧
//! 落地，未在冻结清单中，命令不在本卡开放，提案在 feedback 申报 W0。

use application::{
    AddMetricInput, CreateExperimentRequest, CreateResultInput, CreateVariantInput,
    ExperimentService, UpdateExperimentInput,
};
use domain::experiments::{
    ExperimentDetail, ExperimentMetricRecord, ExperimentProjectRecord, ExperimentRecord,
    ExperimentResultRecord, ExperimentVariantRecord,
};
use serde::Deserialize;
use shared::error::AppError;
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_experiment_handles;

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 实验主记录 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ExperimentDto {
    pub id: String,
    pub experiment_name: String,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub experiment_type: String,
    pub experiment_status: String,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub created_at: String,
}

/// 实验组 / 对照组 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ExperimentVariantDto {
    pub id: String,
    pub experiment_id: String,
    pub variant_name: String,
    pub variant_type: String,
    pub variable_configuration_json: Option<String>,
}

/// 参与项目 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ExperimentProjectDto {
    pub id: String,
    pub experiment_id: String,
    pub variant_id: Option<String>,
    pub project_id: String,
}

/// 评价指标 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ExperimentMetricDto {
    pub id: String,
    pub experiment_id: String,
    pub metric_code: String,
    pub evaluation_method: Option<String>,
}

/// 实验结果 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ExperimentResultDto {
    pub id: String,
    pub experiment_id: String,
    pub result_summary: Option<String>,
    pub statistical_result_json: Option<String>,
    pub limitations: Option<String>,
    pub conclusion: Option<String>,
    pub created_at: String,
}

/// 实验详情 DTO（主记录 + 分组 / 项目 / 指标）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ExperimentDetailDto {
    pub experiment: ExperimentDto,
    pub variants: Vec<ExperimentVariantDto>,
    pub projects: Vec<ExperimentProjectDto>,
    pub metrics: Vec<ExperimentMetricDto>,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 实验列表查询（可按状态过滤）。
#[derive(Debug, Deserialize, Type)]
pub struct ListExperimentsQuery {
    pub status: Option<String>,
}

/// 按 ID 读取命令入参。
#[derive(Debug, Deserialize, Type)]
pub struct GetExperimentPayload {
    pub experiment_id: String,
}

/// 创建实验的分组入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateVariantPayload {
    pub variant_name: String,
    pub variant_type: String,
    pub variable_configuration_json: Option<String>,
}

/// 创建实验的评价指标入参。
#[derive(Debug, Deserialize, Type)]
pub struct AddMetricPayload {
    pub metric_code: String,
    pub evaluation_method: Option<String>,
}

/// 创建实验入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateExperimentPayload {
    pub experiment_name: String,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub experiment_type: String,
    pub status: Option<String>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub variants: Vec<CreateVariantPayload>,
    pub metrics: Vec<AddMetricPayload>,
}

/// 更新实验入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateExperimentPayload {
    pub experiment_id: String,
    pub experiment_name: Option<String>,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub status: Option<String>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
}

/// 记录实验结果入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateResultPayload {
    pub experiment_id: String,
    pub result_summary: Option<String>,
    pub statistical_result_json: Option<String>,
    pub limitations: Option<String>,
    pub conclusion: Option<String>,
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

/// 列出实验，可按状态过滤，创建时间最新在前。
#[tauri::command]
pub async fn experiment_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListExperimentsQuery,
) -> Result<Vec<ExperimentDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_experiment_handles(&state, &trace)?;
    let experiments = handles
        .service
        .list_experiments(query.status.as_deref(), &trace)
        .await?;
    Ok(experiments.into_iter().map(experiment_dto).collect())
}

/// 按 ID 读取实验详情。
#[tauri::command]
pub async fn experiment_get(
    state: tauri::State<'_, crate::state::AppState>,
    payload: GetExperimentPayload,
) -> Result<ExperimentDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_experiment_handles(&state, &trace)?;
    let detail = handles
        .service
        .get_experiment(&payload.experiment_id, &trace)
        .await?;
    Ok(detail_dto(detail))
}

/// 创建实验，并随实验落分组与评价指标。
#[tauri::command]
pub async fn experiment_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateExperimentPayload,
) -> Result<ExperimentDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_experiment_handles(&state, &trace)?;
    let variants = payload
        .variants
        .into_iter()
        .map(|variant| CreateVariantInput {
            variant_name: variant.variant_name,
            variant_type: variant.variant_type,
            variable_configuration_json: variant.variable_configuration_json,
        })
        .collect();
    let metrics = payload
        .metrics
        .into_iter()
        .map(|metric| AddMetricInput {
            metric_code: metric.metric_code,
            evaluation_method: metric.evaluation_method,
        })
        .collect();
    let detail = handles
        .service
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: payload.experiment_name,
                objective: payload.objective,
                hypothesis: payload.hypothesis,
                experiment_type: payload.experiment_type,
                status: payload.status,
                start_at: payload.start_at,
                end_at: payload.end_at,
                variants,
                metrics,
            },
            &trace,
        )
        .await?;
    Ok(detail_dto(detail))
}

/// 更新实验可变字段（未传字段保持原值）。
#[tauri::command]
pub async fn experiment_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateExperimentPayload,
) -> Result<ExperimentDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_experiment_handles(&state, &trace)?;
    let experiment = handles
        .service
        .update_experiment(
            &payload.experiment_id,
            UpdateExperimentInput {
                experiment_name: payload.experiment_name,
                objective: payload.objective,
                hypothesis: payload.hypothesis,
                status: payload.status,
                start_at: payload.start_at,
                end_at: payload.end_at,
            },
            &trace,
        )
        .await?;
    Ok(experiment_dto(experiment))
}

/// 记录实验结果：结论须带样本范围与局限；统计结果缺失以 NULL 承载。
#[tauri::command]
pub async fn experiment_result_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateResultPayload,
) -> Result<ExperimentResultDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_experiment_handles(&state, &trace)?;
    let result = handles
        .service
        .create_result(
            CreateResultInput {
                experiment_id: payload.experiment_id,
                result_summary: payload.result_summary,
                statistical_result_json: payload.statistical_result_json,
                limitations: payload.limitations,
                conclusion: payload.conclusion,
            },
            &trace,
        )
        .await?;
    Ok(result_dto(result))
}

// ---------------------------------------------------------------------------
// 内部 DTO 辅助
// ---------------------------------------------------------------------------

fn experiment_dto(experiment: ExperimentRecord) -> ExperimentDto {
    ExperimentDto {
        id: experiment.id,
        experiment_name: experiment.experiment_name,
        objective: experiment.objective,
        hypothesis: experiment.hypothesis,
        experiment_type: experiment.experiment_type.as_str().to_owned(),
        experiment_status: experiment.status.as_str().to_owned(),
        start_at: experiment.start_at,
        end_at: experiment.end_at,
        created_at: experiment.created_at,
    }
}

fn variant_dto(variant: ExperimentVariantRecord) -> ExperimentVariantDto {
    ExperimentVariantDto {
        id: variant.id,
        experiment_id: variant.experiment_id,
        variant_name: variant.variant_name,
        variant_type: variant.variant_type.as_str().to_owned(),
        variable_configuration_json: variant.variable_configuration_json,
    }
}

fn project_dto(project: ExperimentProjectRecord) -> ExperimentProjectDto {
    ExperimentProjectDto {
        id: project.id,
        experiment_id: project.experiment_id,
        variant_id: project.variant_id,
        project_id: project.project_id,
    }
}

fn metric_dto(metric: ExperimentMetricRecord) -> ExperimentMetricDto {
    ExperimentMetricDto {
        id: metric.id,
        experiment_id: metric.experiment_id,
        metric_code: metric.metric_code,
        evaluation_method: metric.evaluation_method,
    }
}

fn result_dto(result: ExperimentResultRecord) -> ExperimentResultDto {
    ExperimentResultDto {
        id: result.id,
        experiment_id: result.experiment_id,
        result_summary: result.result_summary,
        statistical_result_json: result.statistical_result_json,
        limitations: result.limitations,
        conclusion: result.conclusion,
        created_at: result.created_at,
    }
}

fn detail_dto(detail: ExperimentDetail) -> ExperimentDetailDto {
    ExperimentDetailDto {
        experiment: experiment_dto(detail.experiment),
        variants: detail.variants.into_iter().map(variant_dto).collect(),
        projects: detail.projects.into_iter().map(project_dto).collect(),
        metrics: detail.metrics.into_iter().map(metric_dto).collect(),
    }
}
