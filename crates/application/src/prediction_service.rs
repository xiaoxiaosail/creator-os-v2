//! 预测域用例服务（模型 / 版本 / 特征 / 运行 / 结果 / 快照 / 误差 / 校准）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加（docs/06 §5.3）。
//! 本层不写 SQL、不接触运行时；错误口径：校验失败 `VALIDATION_FAILED`；记录不存在
//! `NOT_FOUND`；唯一 / 外键冲突 `CONFLICT` / `PRECONDITION_FAILED`（均为 shared 冻结错误码，
//! 不新增码）。
//!
//! 领域规则（docs/14）：
//! - 正式模型版本不可变：算法 / 特征 schema / 参数修改必须创建新版本；
//! - 每次预测绑定模型版本、目标版本、预测时间与数据截止时间；`data_cutoff_at` 不得晚于
//!   `prediction_time`，防止未来数据泄漏；
//! - 特征快照保存后不可修改；预测记录只追加不覆盖；
//! - 无校准依据时 `confidence_level` / `probability` 为 `None`，不填 0、不伪造；
//! - `relative_error` 在 actual 为 0 或缺失时为 `None`；误差是派生数据，重算不修改原始预测与观测。

use domain::prediction::{
    AlgorithmType, FeatureSnapshotRecord, ModelCalibrationRecord, NewFeatureSnapshot,
    NewModelCalibration, NewPredictionModel, NewPredictionModelVersion, NewPredictionResult,
    NewPredictionRun, PredictionAuditPort, PredictionErrorRecord, PredictionModelRecord,
    PredictionModelRepository, PredictionModelStatus, PredictionModelVersionRecord,
    PredictionResultRecord, PredictionRunRecord, PredictionRunRepository, PredictionStatus,
    PredictionTargetType, ScenarioType,
};
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 文本字段最大长度。
const TEXT_MAX: usize = 500;

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建预测模型入参（内部能力；`prediction_model_create` 未在 docs/17 冻结清单，不开放命令）。
#[derive(Debug, Clone)]
pub struct CreatePredictionModelInput {
    pub model_code: String,
    pub model_name: String,
    pub platform_id: Option<String>,
    pub model_type: String,
    pub description: Option<String>,
}

/// 创建模型版本入参。
#[derive(Debug, Clone)]
pub struct CreatePredictionVersionInput {
    pub prediction_model_id: String,
    pub algorithm_type: String,
    pub feature_schema_version: String,
    pub model_parameters_json: Option<String>,
    pub training_data_period: Option<String>,
    pub validation_method: Option<String>,
    pub created_by: Option<String>,
}

/// 创建预测运行入参。
#[derive(Debug, Clone)]
pub struct CreatePredictionRunInput {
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

/// 执行预测时的单条结果入参。
#[derive(Debug, Clone)]
pub struct ExecuteResultInput {
    pub metric_code: String,
    pub predicted_value: Option<f64>,
    pub lower_bound: Option<f64>,
    pub upper_bound: Option<f64>,
    pub confidence_level: Option<f64>,
    pub scenario_type: String,
    pub probability: Option<f64>,
    pub unit: Option<String>,
}

/// 特征快照入参（快照保存后不可修改）。
#[derive(Debug, Clone)]
pub struct SnapshotInput {
    pub feature_schema_version: String,
    pub feature_values_json: Option<String>,
    pub source_summary_json: Option<String>,
}

/// 执行预测运行入参。
#[derive(Debug, Clone)]
pub struct ExecutePredictionInput {
    pub run_id: String,
    pub status: String,
    pub snapshot: SnapshotInput,
    pub results: Vec<ExecuteResultInput>,
}

/// 重算误差入参（actual_observation_id 关联 performance_observations；观测取值由 W6-03 接入）。
#[derive(Debug, Clone)]
pub struct RecalculateErrorInput {
    pub run_id: String,
    pub metric_code: String,
    pub actual_observation_id: Option<String>,
    pub actual_value: f64,
}

/// 创建模型校准入参（内部能力；`prediction_calibration_create` 未在冻结清单，不开放命令）。
#[derive(Debug, Clone)]
pub struct CreateCalibrationInput {
    pub prediction_model_version_id: String,
    pub calibration_period_start: Option<String>,
    pub calibration_period_end: Option<String>,
    pub calibration_method: String,
    pub calibration_parameters_json: Option<String>,
    pub validation_result_json: Option<String>,
    pub calibration_status: String,
}

/// 模型详情（模型 + 版本列表）。
#[derive(Debug, Clone)]
pub struct PredictionModelDetail {
    pub model: PredictionModelRecord,
    pub versions: Vec<PredictionModelVersionRecord>,
}

/// 预测运行详情（运行 + 特征快照 + 结果）。
#[derive(Debug, Clone)]
pub struct PredictionRunDetail {
    pub run: PredictionRunRecord,
    pub snapshot: Option<FeatureSnapshotRecord>,
    pub results: Vec<PredictionResultRecord>,
}

// ---------------------------------------------------------------------------
// 服务
// ---------------------------------------------------------------------------

/// 预测域用例服务。
pub struct PredictionService<Models, Runs, Audit> {
    models: Models,
    runs: Runs,
    audit: Audit,
}

impl<Models, Runs, Audit> PredictionService<Models, Runs, Audit>
where
    Models: PredictionModelRepository,
    Runs: PredictionRunRepository,
    Audit: PredictionAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(models: Models, runs: Runs, audit: Audit) -> Self {
        Self {
            models,
            runs,
            audit,
        }
    }

    /// 创建预测模型（初始 `draft`；模型版本另行创建）。
    pub async fn create_model(
        &self,
        input: CreatePredictionModelInput,
        trace: &TraceId,
    ) -> Result<PredictionModelRecord, AppError> {
        let model_code = require_text("model_code", &input.model_code, TEXT_MAX, trace)?;
        let model_name = require_text("model_name", &input.model_name, TEXT_MAX, trace)?;
        let model_type = require_text("model_type", &input.model_type, TEXT_MAX, trace)?;
        let platform_id = optional_text(input.platform_id, trace)?;
        let description = optional_text(input.description, trace)?;

        let now = current_timestamp_iso();
        let new_model = NewPredictionModel {
            id: new_uuid(),
            model_code,
            model_name,
            platform_id,
            model_type,
            description,
            created_at: now.clone(),
        };
        let model = self.models.create_model(&new_model).await?;

        self.record_audit(
            ActorType::User,
            "prediction.model.create",
            &model.id,
            Some(json!({ "model_code": model.model_code, "model_type": model.model_type })),
            trace,
        )
        .await?;

        Ok(model)
    }

    /// 列出全部预测模型及其版本。
    pub async fn list_models(
        &self,
        trace: &TraceId,
    ) -> Result<Vec<PredictionModelDetail>, AppError> {
        let _ = trace;
        let models = self.models.list_models().await?;
        let mut details = Vec::with_capacity(models.len());
        for model in models {
            let versions = self.models.list_versions(&model.id).await?;
            details.push(PredictionModelDetail { model, versions });
        }
        Ok(details)
    }

    /// 创建模型版本（草稿；算法、特征 schema、参数、训练/验证信息落库后不可变）。
    pub async fn create_version(
        &self,
        input: CreatePredictionVersionInput,
        trace: &TraceId,
    ) -> Result<PredictionModelVersionRecord, AppError> {
        let model_id = require_text(
            "prediction_model_id",
            &input.prediction_model_id,
            TEXT_MAX,
            trace,
        )?;
        let model = self
            .models
            .find_model(&model_id)
            .await?
            .ok_or_else(|| not_found("预测模型不存在", trace))?;

        let algorithm_type = parse_algorithm(&input.algorithm_type, trace)?;
        let feature_schema_version = require_text(
            "feature_schema_version",
            &input.feature_schema_version,
            TEXT_MAX,
            trace,
        )?;
        let model_parameters_json = optional_text(input.model_parameters_json, trace)?;
        let training_data_period = optional_text(input.training_data_period, trace)?;
        let validation_method = optional_text(input.validation_method, trace)?;

        let version_number = self.next_version_number(&model.id).await?;
        let now = current_timestamp_iso();
        let new_version = NewPredictionModelVersion {
            id: new_uuid(),
            prediction_model_id: model.id.clone(),
            version_number,
            algorithm_type,
            feature_schema_version,
            model_parameters_json,
            training_data_period,
            validation_method,
            created_at: now.clone(),
        };
        let version = self.models.create_version(&new_version).await?;

        self.record_audit(
            ActorType::User,
            "prediction.model.version_create",
            &version.id,
            Some(json!({
                "prediction_model_id": model.id,
                "version_number": version.version_number,
                "algorithm_type": version.algorithm_type.as_str(),
            })),
            trace,
        )
        .await?;

        Ok(version)
    }

    /// 启用模型版本：校验特征 schema 已声明；同模型旧启用版本停用（docs/14 §6.1）。
    pub async fn enable_version(
        &self,
        version_id: &str,
        trace: &TraceId,
    ) -> Result<PredictionModelVersionRecord, AppError> {
        let version = self
            .models
            .find_version(version_id)
            .await?
            .ok_or_else(|| not_found("预测模型版本不存在", trace))?;

        if version.feature_schema_version.trim().is_empty() {
            return Err(validation_failed(
                "feature_schema_version",
                "启用前必须声明特征 schema 版本",
                trace,
            ));
        }

        let siblings = self
            .models
            .list_versions(&version.prediction_model_id)
            .await?;
        for sibling in siblings {
            if sibling.version_status == PredictionModelStatus::Enabled && sibling.id != version.id
            {
                self.models
                    .update_version_status(&sibling.id, PredictionModelStatus::Disabled)
                    .await?;
            }
        }
        let affected = self
            .models
            .update_version_status(&version.id, PredictionModelStatus::Enabled)
            .await?;
        if affected == 0 {
            return Err(not_found("预测模型版本不存在", trace));
        }
        let enabled = self
            .models
            .find_version(&version.id)
            .await?
            .ok_or_else(|| not_found("预测模型版本不存在", trace))?;

        self.record_audit(
            ActorType::User,
            "prediction.model.version_enable",
            &enabled.id,
            Some(json!({ "version_number": enabled.version_number })),
            trace,
        )
        .await?;

        Ok(enabled)
    }

    /// 创建预测运行（状态 `pending`；绑定模型版本、目标版本与数据截止时间，历史运行不被覆盖）。
    pub async fn create_run(
        &self,
        input: CreatePredictionRunInput,
        trace: &TraceId,
    ) -> Result<PredictionRunRecord, AppError> {
        let project_id = require_text("project_id", &input.project_id, TEXT_MAX, trace)?;
        let target_type = parse_target_type(&input.target_type, trace)?;
        let target_id = require_text("target_id", &input.target_id, TEXT_MAX, trace)?;
        let prediction_time =
            require_text("prediction_time", &input.prediction_time, TEXT_MAX, trace)?;
        let data_cutoff_at =
            require_text("data_cutoff_at", &input.data_cutoff_at, TEXT_MAX, trace)?;

        if data_cutoff_at > prediction_time {
            return Err(validation_failed(
                "data_cutoff_at",
                "数据截止时间不得晚于预测时间（防未来数据泄漏）",
                trace,
            ));
        }

        let version = self
            .models
            .find_version(&input.prediction_model_version_id)
            .await?
            .ok_or_else(|| not_found("预测模型版本不存在", trace))?;
        if version.version_status != PredictionModelStatus::Enabled {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "只有启用中的模型版本可发起预测",
                Some(json!({ "version_status": version.version_status.as_str() })),
                trace.clone(),
            ));
        }

        let platform_id = optional_text(input.platform_id, trace)?;
        let horizon = optional_text(input.prediction_horizon, trace)?;

        let now = current_timestamp_iso();
        let new_run = NewPredictionRun {
            id: new_uuid(),
            project_id,
            prediction_model_version_id: version.id,
            target_type,
            target_id,
            target_version_id: input.target_version_id,
            prediction_time: prediction_time.clone(),
            prediction_horizon: horizon,
            platform_id,
            prediction_status: PredictionStatus::Pending,
            data_cutoff_at,
            feature_snapshot_id: None,
            created_at: now,
        };
        let run = self.runs.create_run(&new_run).await?;

        self.record_audit(
            ActorType::Ai,
            "prediction.run.create",
            &run.id,
            Some(json!({
                "target_type": run.target_type.as_str(),
                "target_id": run.target_id,
                "model_version_id": run.prediction_model_version_id,
                "prediction_time": run.prediction_time,
                "data_cutoff_at": run.data_cutoff_at,
            })),
            trace,
        )
        .await?;

        Ok(run)
    }

    /// 执行预测：写入特征快照（不可变）与结果；校验区间、概率 / 置信度口径；缺失维度不填 0。
    pub async fn execute_run(
        &self,
        input: ExecutePredictionInput,
        trace: &TraceId,
    ) -> Result<PredictionRunDetail, AppError> {
        let run = self
            .runs
            .find_run(&input.run_id)
            .await?
            .ok_or_else(|| not_found("预测运行不存在", trace))?;
        if run.prediction_status.is_terminal() {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "预测运行已结束，不能重复执行",
                Some(json!({ "field": "run_id", "status": run.prediction_status.as_str() })),
                trace.clone(),
            ));
        }

        let status = parse_status(&input.status, trace)?;
        if !matches!(
            status,
            PredictionStatus::Completed | PredictionStatus::InsufficientData
        ) {
            return Err(validation_failed(
                "status",
                "执行结果只能落为 completed 或 insufficient_data",
                trace,
            ));
        }

        let snapshot = self.build_snapshot(&run.id, &input.snapshot, trace).await?;

        for raw in &input.results {
            let metric_code = require_text("metric_code", &raw.metric_code, TEXT_MAX, trace)?;
            let scenario = parse_scenario(&raw.scenario_type, trace)?;
            validate_bounds(raw, trace)?;
            if let Some(confidence) = raw.confidence_level {
                if !(0.0..=1.0).contains(&confidence) {
                    return Err(validation_failed(
                        "confidence_level",
                        "置信水平必须在 0–1 之间",
                        trace,
                    ));
                }
            }
            if let Some(probability) = raw.probability {
                if !(0.0..=1.0).contains(&probability) {
                    return Err(validation_failed(
                        "probability",
                        "概率必须在 0–1 之间",
                        trace,
                    ));
                }
            }
            let now = current_timestamp_iso();
            let new_result = NewPredictionResult {
                id: new_uuid(),
                prediction_run_id: run.id.clone(),
                metric_code,
                predicted_value: raw.predicted_value,
                lower_bound: raw.lower_bound,
                upper_bound: raw.upper_bound,
                confidence_level: raw.confidence_level,
                scenario_type: scenario,
                probability: raw.probability,
                unit: optional_text(raw.unit.clone(), trace)?,
                created_at: now,
            };
            self.runs.add_result(&new_result).await?;
        }

        self.runs
            .update_run_status(&run.id, status, Some(&snapshot.id))
            .await?;

        let after = json!({
            "prediction_status": status.as_str(),
            "results": input.results.len(),
            "feature_schema_version": snapshot.feature_schema_version,
        });
        self.record_audit(
            ActorType::Ai,
            "prediction.run.execute",
            &run.id,
            Some(after),
            trace,
        )
        .await?;

        self.get_run(&run.id, trace).await
    }

    /// 按 ID 读取预测运行详情（运行 + 快照 + 结果）。
    pub async fn get_run(
        &self,
        run_id: &str,
        trace: &TraceId,
    ) -> Result<PredictionRunDetail, AppError> {
        let run = self
            .runs
            .find_run(run_id)
            .await?
            .ok_or_else(|| not_found("预测运行不存在", trace))?;
        let snapshot = match &run.feature_snapshot_id {
            Some(snapshot_id) => self.runs.find_snapshot(snapshot_id).await?,
            None => None,
        };
        let results = self.runs.list_results(&run.id).await?;
        Ok(PredictionRunDetail {
            run,
            snapshot,
            results,
        })
    }

    /// 按项目（可空对象类型 / 对象 ID 过滤）列出预测运行，最新在前。
    pub async fn list_runs(
        &self,
        project_id: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
        trace: &TraceId,
    ) -> Result<Vec<PredictionRunRecord>, AppError> {
        let _ = trace;
        self.runs
            .list_runs(project_id, target_type, target_id)
            .await
    }

    /// 比较同一对象两次预测（不同模型版本或不同时间）。
    pub async fn compare(
        &self,
        left_run_id: &str,
        right_run_id: &str,
        trace: &TraceId,
    ) -> Result<(PredictionRunDetail, PredictionRunDetail), AppError> {
        let left = self.get_run(left_run_id, trace).await?;
        let right = self.get_run(right_run_id, trace).await?;
        if left.run.target_id != right.run.target_id {
            return Err(validation_failed(
                "right_run_id",
                "只能比较同一预测对象的两次运行",
                trace,
            ));
        }
        Ok((left, right))
    }

    /// 按运行列出误差记录。
    pub async fn list_errors(
        &self,
        run_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<PredictionErrorRecord>, AppError> {
        let _ = trace;
        self.runs.list_errors(run_id).await
    }

    /// 重算误差：派生数据可重算；原始预测结果与观测值不被覆盖。
    /// absolute_error = actual − predicted；relative_error 在 actual 非零时计算，否则 NULL；
    /// interval_covered 在区间存在时判断实际值是否落在区间内，否则 NULL（docs/14 §7.2）。
    pub async fn recalculate_error(
        &self,
        input: RecalculateErrorInput,
        trace: &TraceId,
    ) -> Result<PredictionErrorRecord, AppError> {
        let result = self
            .runs
            .list_results(&input.run_id)
            .await?
            .into_iter()
            .find(|r| r.metric_code == input.metric_code)
            .ok_or_else(|| not_found("预测结果不存在", trace))?;

        let predicted = result.predicted_value;
        let absolute_error = predicted.map(|p| input.actual_value - p);
        let relative_error = if input.actual_value != 0.0 {
            predicted.map(|p| (input.actual_value - p) / input.actual_value)
        } else {
            None
        };
        let interval_covered = match (result.lower_bound, result.upper_bound) {
            (Some(lower), Some(upper)) => {
                Some(input.actual_value >= lower && input.actual_value <= upper)
            }
            _ => None,
        };

        let calculated_at = current_timestamp_iso();
        let error = PredictionErrorRecord {
            id: self
                .runs
                .find_error(&input.run_id, &input.metric_code)
                .await?
                .map(|existing| existing.id)
                .unwrap_or_else(new_uuid),
            prediction_run_id: input.run_id.clone(),
            actual_observation_id: input.actual_observation_id,
            metric_code: input.metric_code.clone(),
            absolute_error,
            relative_error,
            interval_covered,
            calculated_at,
        };
        let saved = self.runs.upsert_error(&error).await?;

        self.record_audit(
            ActorType::System,
            "prediction.error.recalculate",
            &saved.id,
            Some(json!({
                "prediction_run_id": saved.prediction_run_id,
                "metric_code": saved.metric_code,
                "absolute_error": saved.absolute_error,
                "relative_error": saved.relative_error,
                "interval_covered": saved.interval_covered,
            })),
            trace,
        )
        .await?;

        Ok(saved)
    }

    /// 记录模型校准（内部能力；校准结果不反向修改历史预测，docs/14 §6.4）。
    pub async fn create_calibration(
        &self,
        input: CreateCalibrationInput,
        trace: &TraceId,
    ) -> Result<ModelCalibrationRecord, AppError> {
        let version = self
            .models
            .find_version(&input.prediction_model_version_id)
            .await?
            .ok_or_else(|| not_found("预测模型版本不存在", trace))?;
        let method = require_text(
            "calibration_method",
            &input.calibration_method,
            TEXT_MAX,
            trace,
        )?;
        let status = require_text(
            "calibration_status",
            &input.calibration_status,
            TEXT_MAX,
            trace,
        )?;

        let now = current_timestamp_iso();
        let new_calibration = NewModelCalibration {
            id: new_uuid(),
            prediction_model_version_id: version.id.clone(),
            calibration_period_start: optional_text(input.calibration_period_start, trace)?,
            calibration_period_end: optional_text(input.calibration_period_end, trace)?,
            calibration_method: method,
            calibration_parameters_json: optional_text(input.calibration_parameters_json, trace)?,
            validation_result_json: optional_text(input.validation_result_json, trace)?,
            calibration_status: status,
            created_at: now.clone(),
        };
        let calibration = self.models.create_calibration(&new_calibration).await?;

        self.record_audit(
            ActorType::User,
            "prediction.calibration.create",
            &calibration.id,
            Some(json!({ "prediction_model_version_id": version.id })),
            trace,
        )
        .await?;

        Ok(calibration)
    }

    // ------------------------------------------------------------------
    // 内部辅助
    // ------------------------------------------------------------------

    async fn build_snapshot(
        &self,
        run_id: &str,
        input: &SnapshotInput,
        trace: &TraceId,
    ) -> Result<FeatureSnapshotRecord, AppError> {
        let feature_schema_version = require_text(
            "feature_schema_version",
            &input.feature_schema_version,
            TEXT_MAX,
            trace,
        )?;
        let now = current_timestamp_iso();
        let new_snapshot = NewFeatureSnapshot {
            id: new_uuid(),
            prediction_run_id: run_id.to_owned(),
            feature_schema_version,
            feature_values_json: optional_text(input.feature_values_json.clone(), trace)?,
            source_summary_json: optional_text(input.source_summary_json.clone(), trace)?,
            created_at: now,
        };
        self.runs.create_snapshot(&new_snapshot).await
    }

    async fn next_version_number(&self, model_id: &str) -> Result<i32, AppError> {
        let versions = self.models.list_versions(model_id).await?;
        let next = versions.iter().map(|v| v.version_number).max().unwrap_or(0) + 1;
        Ok(next)
    }

    async fn record_audit(
        &self,
        actor: ActorType,
        action: &str,
        resource_id: &str,
        after: Option<serde_json::Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    actor,
                    action,
                    "prediction_run",
                    OperationStatus::Success,
                    None,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 校验辅助
// ---------------------------------------------------------------------------

fn validate_bounds(raw: &ExecuteResultInput, trace: &TraceId) -> Result<(), AppError> {
    if let (Some(lower), Some(upper)) = (raw.lower_bound, raw.upper_bound) {
        if lower > upper {
            return Err(validation_failed("upper_bound", "下界不得大于上界", trace));
        }
        if let Some(predicted) = raw.predicted_value {
            if predicted < lower || predicted > upper {
                return Err(validation_failed(
                    "predicted_value",
                    "预测值必须落在预测区间内",
                    trace,
                ));
            }
        }
    }
    Ok(())
}

fn parse_algorithm(value: &str, trace: &TraceId) -> Result<AlgorithmType, AppError> {
    AlgorithmType::from_code(value.trim())
        .ok_or_else(|| validation_failed("algorithm_type", "算法类型不合法", trace))
}

fn parse_target_type(value: &str, trace: &TraceId) -> Result<PredictionTargetType, AppError> {
    PredictionTargetType::from_code(value.trim())
        .ok_or_else(|| validation_failed("target_type", "预测对象类型不合法", trace))
}

fn parse_scenario(value: &str, trace: &TraceId) -> Result<ScenarioType, AppError> {
    ScenarioType::from_code(value.trim())
        .ok_or_else(|| validation_failed("scenario_type", "情景类型不合法", trace))
}

fn parse_status(value: &str, trace: &TraceId) -> Result<PredictionStatus, AppError> {
    PredictionStatus::from_code(value.trim())
        .ok_or_else(|| validation_failed("status", "预测状态不合法", trace))
}

fn require_text(field: &str, value: &str, max: usize, trace: &TraceId) -> Result<String, AppError> {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        return Err(validation_failed(field, "不能为空", trace));
    }
    if trimmed.chars().count() > max {
        return Err(validation_failed(
            field,
            &format!("长度不能超过 {max} 字符"),
            trace,
        ));
    }
    Ok(trimmed)
}

fn optional_text(value: Option<String>, trace: &TraceId) -> Result<Option<String>, AppError> {
    match value {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                if trimmed.chars().count() > TEXT_MAX {
                    return Err(validation_failed(
                        "text",
                        &format!("长度不能超过 {TEXT_MAX} 字符"),
                        trace,
                    ));
                }
                Ok(Some(trimmed))
            }
        }
        None => Ok(None),
    }
}

fn validation_failed(field: &str, message: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        message,
        Some(json!({ "field": field })),
        trace.clone(),
    )
}

fn not_found(message: &str, trace: &TraceId) -> AppError {
    AppError::new(ErrorCode::NOT_FOUND, message, None, trace.clone())
}
