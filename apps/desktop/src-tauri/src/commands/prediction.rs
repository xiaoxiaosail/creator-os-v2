//! 预测域 IPC 命令（docs/17 §5.4：模型 / 版本 / 运行 / 误差）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、区间
//! 校验、概率 / 置信度口径与错误码由服务层返回，错误统一走 [`AppError`] 信封。
//!
//! 本卡只暴露 docs/17 冻结清单内命令；`prediction_model_create`、
//! `prediction_model_version_disable`、`prediction_calibration_create`、
//! `prediction_experiment_create` 未在冻结清单中，对应仓储 / 服务能力已落地，命令不在本卡
//! 开放，提案在 feedback 申报 W0。

use application::{
    CreatePredictionRunInput, CreatePredictionVersionInput, ExecutePredictionInput,
    ExecuteResultInput, PredictionModelDetail, PredictionRunDetail, RecalculateErrorInput,
    SnapshotInput,
};
use domain::prediction::{
    FeatureSnapshotRecord, PredictionErrorRecord, PredictionModelRecord,
    PredictionModelVersionRecord, PredictionResultRecord, PredictionRunRecord,
};
use serde::Deserialize;
use shared::error::AppError;
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_prediction_handles;

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 预测模型 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PredictionModelDto {
    pub id: String,
    pub model_code: String,
    pub model_name: String,
    pub platform_id: Option<String>,
    pub model_type: String,
    pub description: Option<String>,
    pub status: String,
    pub created_at: String,
}

/// 预测模型版本 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PredictionModelVersionDto {
    pub id: String,
    pub prediction_model_id: String,
    pub version_number: i32,
    pub algorithm_type: String,
    pub feature_schema_version: String,
    pub model_parameters_json: Option<String>,
    pub training_data_period: Option<String>,
    pub validation_method: Option<String>,
    pub version_status: String,
    pub created_at: String,
}

/// 预测模型详情 DTO（模型 + 版本列表）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PredictionModelDetailDto {
    pub model: PredictionModelDto,
    pub versions: Vec<PredictionModelVersionDto>,
}

/// 预测结果 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PredictionResultDto {
    pub id: String,
    pub prediction_run_id: String,
    pub metric_code: String,
    pub predicted_value: Option<f64>,
    pub lower_bound: Option<f64>,
    pub upper_bound: Option<f64>,
    pub confidence_level: Option<f64>,
    pub scenario_type: String,
    pub probability: Option<f64>,
    pub unit: Option<String>,
    pub created_at: String,
}

/// 特征快照 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct FeatureSnapshotDto {
    pub id: String,
    pub prediction_run_id: String,
    pub feature_schema_version: String,
    pub feature_values_json: Option<String>,
    pub source_summary_json: Option<String>,
    pub created_at: String,
}

/// 预测运行 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PredictionRunDto {
    pub id: String,
    pub project_id: String,
    pub prediction_model_version_id: String,
    pub target_type: String,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub prediction_time: String,
    pub prediction_horizon: Option<String>,
    pub platform_id: Option<String>,
    pub prediction_status: String,
    pub data_cutoff_at: String,
    pub feature_snapshot_id: Option<String>,
    pub created_at: String,
}

/// 预测运行详情 DTO（运行 + 快照 + 结果）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PredictionRunDetailDto {
    pub run: PredictionRunDto,
    pub snapshot: Option<FeatureSnapshotDto>,
    pub results: Vec<PredictionResultDto>,
}

/// 预测误差 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PredictionErrorDto {
    pub id: String,
    pub prediction_run_id: String,
    pub actual_observation_id: Option<String>,
    pub metric_code: String,
    pub absolute_error: Option<f64>,
    pub relative_error: Option<f64>,
    pub interval_covered: Option<bool>,
    pub calculated_at: String,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建模型版本入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreatePredictionVersionPayload {
    pub prediction_model_id: String,
    pub algorithm_type: String,
    pub feature_schema_version: String,
    pub model_parameters_json: Option<String>,
    pub training_data_period: Option<String>,
    pub validation_method: Option<String>,
    pub created_by: Option<String>,
}

/// 启用命令入参。
#[derive(Debug, Deserialize, Type)]
pub struct PredictionModelVersionPayload {
    pub version_id: String,
}

/// 创建预测运行入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreatePredictionRunPayload {
    pub project_id: String,
    pub prediction_model_version_id: String,
    pub target_type: String,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub prediction_time: String,
    pub prediction_horizon: Option<String>,
    pub platform_id: Option<String>,
    pub data_cutoff_at: String,
}

/// 执行预测结果入参。
#[derive(Debug, Deserialize, Type)]
pub struct ExecuteResultPayload {
    pub metric_code: String,
    pub predicted_value: Option<f64>,
    pub lower_bound: Option<f64>,
    pub upper_bound: Option<f64>,
    pub confidence_level: Option<f64>,
    pub scenario_type: String,
    pub probability: Option<f64>,
    pub unit: Option<String>,
}

/// 特征快照入参。
#[derive(Debug, Deserialize, Type)]
pub struct SnapshotPayload {
    pub feature_schema_version: String,
    pub feature_values_json: Option<String>,
    pub source_summary_json: Option<String>,
}

/// 执行预测运行入参。
#[derive(Debug, Deserialize, Type)]
pub struct ExecutePredictionPayload {
    pub run_id: String,
    pub status: String,
    pub snapshot: SnapshotPayload,
    pub results: Vec<ExecuteResultPayload>,
}

/// 按 ID 读取命令入参。
#[derive(Debug, Deserialize, Type)]
pub struct GetPredictionRunPayload {
    pub run_id: String,
}

/// 预测运行列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListPredictionRunsQuery {
    pub project_id: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
}

/// 两次预测比较入参。
#[derive(Debug, Deserialize, Type)]
pub struct ComparePredictionRunsPayload {
    pub left_run_id: String,
    pub right_run_id: String,
}

/// 误差列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListErrorsQuery {
    pub run_id: String,
}

/// 重算误差入参。
#[derive(Debug, Deserialize, Type)]
pub struct RecalculateErrorPayload {
    pub run_id: String,
    pub metric_code: String,
    pub actual_observation_id: Option<String>,
    pub actual_value: f64,
}

/// 两次预测比较结果 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ComparePredictionRunsDto {
    pub left: PredictionRunDetailDto,
    pub right: PredictionRunDetailDto,
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

/// 列出全部预测模型及其版本。
#[tauri::command]
pub async fn prediction_model_list(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<Vec<PredictionModelDetailDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let details = handles.service.list_models(&trace).await?;
    Ok(details.into_iter().map(model_detail_dto).collect())
}

/// 创建模型版本（算法、特征 schema、参数、训练/验证信息落库后不可变）。
#[tauri::command]
pub async fn prediction_model_version_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreatePredictionVersionPayload,
) -> Result<PredictionModelVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let version = handles
        .service
        .create_version(
            CreatePredictionVersionInput {
                prediction_model_id: payload.prediction_model_id,
                algorithm_type: payload.algorithm_type,
                feature_schema_version: payload.feature_schema_version,
                model_parameters_json: payload.model_parameters_json,
                training_data_period: payload.training_data_period,
                validation_method: payload.validation_method,
                created_by: payload.created_by,
            },
            &trace,
        )
        .await?;
    Ok(version_dto(version))
}

/// 启用模型版本（校验特征 schema；同模型旧启用版本停用）。
#[tauri::command]
pub async fn prediction_model_version_enable(
    state: tauri::State<'_, crate::state::AppState>,
    payload: PredictionModelVersionPayload,
) -> Result<PredictionModelVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let version = handles
        .service
        .enable_version(&payload.version_id, &trace)
        .await?;
    Ok(version_dto(version))
}

/// 创建预测运行（绑定模型版本、目标版本与数据截止时间，状态 `pending`）。
#[tauri::command]
pub async fn prediction_run_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreatePredictionRunPayload,
) -> Result<PredictionRunDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let run = handles
        .service
        .create_run(
            CreatePredictionRunInput {
                project_id: payload.project_id,
                prediction_model_version_id: payload.prediction_model_version_id,
                target_type: payload.target_type,
                target_id: payload.target_id,
                target_version_id: payload.target_version_id,
                prediction_time: payload.prediction_time,
                prediction_horizon: payload.prediction_horizon,
                platform_id: payload.platform_id,
                data_cutoff_at: payload.data_cutoff_at,
            },
            &trace,
        )
        .await?;
    Ok(run_dto(run))
}

/// 执行预测（写入不可变特征快照与结果；无校准概率 / 置信度为 NULL）。
#[tauri::command]
pub async fn prediction_run_execute(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ExecutePredictionPayload,
) -> Result<PredictionRunDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let results = payload
        .results
        .into_iter()
        .map(|item| ExecuteResultInput {
            metric_code: item.metric_code,
            predicted_value: item.predicted_value,
            lower_bound: item.lower_bound,
            upper_bound: item.upper_bound,
            confidence_level: item.confidence_level,
            scenario_type: item.scenario_type,
            probability: item.probability,
            unit: item.unit,
        })
        .collect();
    let detail = handles
        .service
        .execute_run(
            ExecutePredictionInput {
                run_id: payload.run_id,
                status: payload.status,
                snapshot: SnapshotInput {
                    feature_schema_version: payload.snapshot.feature_schema_version,
                    feature_values_json: payload.snapshot.feature_values_json,
                    source_summary_json: payload.snapshot.source_summary_json,
                },
                results,
            },
            &trace,
        )
        .await?;
    Ok(run_detail_dto(detail))
}

/// 按 ID 读取预测运行详情。
#[tauri::command]
pub async fn prediction_run_get(
    state: tauri::State<'_, crate::state::AppState>,
    payload: GetPredictionRunPayload,
) -> Result<PredictionRunDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let detail = handles.service.get_run(&payload.run_id, &trace).await?;
    Ok(run_detail_dto(detail))
}

/// 按项目（可空对象类型 / 对象 ID 过滤）列出预测运行，最新在前。
#[tauri::command]
pub async fn prediction_run_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListPredictionRunsQuery,
) -> Result<Vec<PredictionRunDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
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

/// 比较同一对象两次预测（不同模型版本或不同时间）。
#[tauri::command]
pub async fn prediction_run_compare(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ComparePredictionRunsPayload,
) -> Result<ComparePredictionRunsDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let (left, right) = handles
        .service
        .compare(&payload.left_run_id, &payload.right_run_id, &trace)
        .await?;
    Ok(ComparePredictionRunsDto {
        left: run_detail_dto(left),
        right: run_detail_dto(right),
    })
}

/// 按运行列出误差记录。
#[tauri::command]
pub async fn prediction_error_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListErrorsQuery,
) -> Result<Vec<PredictionErrorDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let errors = handles.service.list_errors(&query.run_id, &trace).await?;
    Ok(errors.into_iter().map(error_dto).collect())
}

/// 重算误差（派生数据；原始预测与观测不被覆盖；actual=0 相对误差为 NULL）。
#[tauri::command]
pub async fn prediction_error_recalculate(
    state: tauri::State<'_, crate::state::AppState>,
    payload: RecalculateErrorPayload,
) -> Result<PredictionErrorDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_prediction_handles(&state, &trace)?;
    let error = handles
        .service
        .recalculate_error(
            RecalculateErrorInput {
                run_id: payload.run_id,
                metric_code: payload.metric_code,
                actual_observation_id: payload.actual_observation_id,
                actual_value: payload.actual_value,
            },
            &trace,
        )
        .await?;
    Ok(error_dto(error))
}

// ---------------------------------------------------------------------------
// 内部 DTO 辅助
// ---------------------------------------------------------------------------

fn model_dto(model: PredictionModelRecord) -> PredictionModelDto {
    PredictionModelDto {
        id: model.id,
        model_code: model.model_code,
        model_name: model.model_name,
        platform_id: model.platform_id,
        model_type: model.model_type,
        description: model.description,
        status: model.status.as_str().to_owned(),
        created_at: model.created_at,
    }
}

fn version_dto(version: PredictionModelVersionRecord) -> PredictionModelVersionDto {
    PredictionModelVersionDto {
        id: version.id,
        prediction_model_id: version.prediction_model_id,
        version_number: version.version_number,
        algorithm_type: version.algorithm_type.as_str().to_owned(),
        feature_schema_version: version.feature_schema_version,
        model_parameters_json: version.model_parameters_json,
        training_data_period: version.training_data_period,
        validation_method: version.validation_method,
        version_status: version.version_status.as_str().to_owned(),
        created_at: version.created_at,
    }
}

fn model_detail_dto(detail: PredictionModelDetail) -> PredictionModelDetailDto {
    PredictionModelDetailDto {
        model: model_dto(detail.model),
        versions: detail.versions.into_iter().map(version_dto).collect(),
    }
}

fn run_dto(run: PredictionRunRecord) -> PredictionRunDto {
    PredictionRunDto {
        id: run.id,
        project_id: run.project_id,
        prediction_model_version_id: run.prediction_model_version_id,
        target_type: run.target_type.as_str().to_owned(),
        target_id: run.target_id,
        target_version_id: run.target_version_id,
        prediction_time: run.prediction_time,
        prediction_horizon: run.prediction_horizon,
        platform_id: run.platform_id,
        prediction_status: run.prediction_status.as_str().to_owned(),
        data_cutoff_at: run.data_cutoff_at,
        feature_snapshot_id: run.feature_snapshot_id,
        created_at: run.created_at,
    }
}

fn result_dto(result: PredictionResultRecord) -> PredictionResultDto {
    PredictionResultDto {
        id: result.id,
        prediction_run_id: result.prediction_run_id,
        metric_code: result.metric_code,
        predicted_value: result.predicted_value,
        lower_bound: result.lower_bound,
        upper_bound: result.upper_bound,
        confidence_level: result.confidence_level,
        scenario_type: result.scenario_type.as_str().to_owned(),
        probability: result.probability,
        unit: result.unit,
        created_at: result.created_at,
    }
}

fn snapshot_dto(snapshot: FeatureSnapshotRecord) -> FeatureSnapshotDto {
    FeatureSnapshotDto {
        id: snapshot.id,
        prediction_run_id: snapshot.prediction_run_id,
        feature_schema_version: snapshot.feature_schema_version,
        feature_values_json: snapshot.feature_values_json,
        source_summary_json: snapshot.source_summary_json,
        created_at: snapshot.created_at,
    }
}

fn run_detail_dto(detail: PredictionRunDetail) -> PredictionRunDetailDto {
    PredictionRunDetailDto {
        run: run_dto(detail.run),
        snapshot: detail.snapshot.map(snapshot_dto),
        results: detail.results.into_iter().map(result_dto).collect(),
    }
}

fn error_dto(error: PredictionErrorRecord) -> PredictionErrorDto {
    PredictionErrorDto {
        id: error.id,
        prediction_run_id: error.prediction_run_id,
        actual_observation_id: error.actual_observation_id,
        metric_code: error.metric_code,
        absolute_error: error.absolute_error,
        relative_error: error.relative_error,
        interval_covered: error.interval_covered,
        calculated_at: error.calculated_at,
    }
}
