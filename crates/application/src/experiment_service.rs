//! 创作实验域用例服务（实验、分组、参与项目、评价指标、实验结果）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加（docs/06 §5.3）。
//! 本层不写 SQL、不接触运行时；错误口径：校验失败 `VALIDATION_FAILED`；记录不存在
//! `NOT_FOUND`；唯一 / 外键冲突 `CONFLICT` / `PRECONDITION_FAILED`（均为 shared 冻结错误码，
//! 不新增码）。
//!
//! 领域规则（docs/04 §5.10；docs/02 §11.5 EXP-001；docs/13 §6.2）：
//! - 实验类型区分严格随机实验 / 准实验 / 观察性比较；
//! - 实验结论必须记录样本范围与局限；不得把简单观察写成因果结论；
//! - 统计结果为原始 JSON 文本，缺失以 NULL 承载，不伪造统计量；
//! - 分组 / 项目 / 指标随实验追加，不覆盖历史记录。

use domain::experiments::{
    ExperimentAuditPort, ExperimentDetail, ExperimentRecord, ExperimentRepository,
    ExperimentStatus, ExperimentType, ExperimentUpdate, NewExperiment, NewExperimentMetric,
    NewExperimentProject, NewExperimentResult, NewExperimentVariant, VariantType,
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

/// 创建实验的分组入参。
#[derive(Debug, Clone)]
pub struct CreateVariantInput {
    pub variant_name: String,
    pub variant_type: String,
    pub variable_configuration_json: Option<String>,
}

/// 创建实验的评价指标入参。
#[derive(Debug, Clone)]
pub struct AddMetricInput {
    pub metric_code: String,
    pub evaluation_method: Option<String>,
}

/// 创建实验入参（可随实验一并落分组与评价指标；参与项目由服务侧方法单独挂接）。
#[derive(Debug, Clone)]
pub struct CreateExperimentRequest {
    pub experiment_name: String,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub experiment_type: String,
    pub status: Option<String>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub variants: Vec<CreateVariantInput>,
    pub metrics: Vec<AddMetricInput>,
}

/// 把项目挂接到实验入参（服务侧能力，不开放 Tauri 命令）。
#[derive(Debug, Clone)]
pub struct AddProjectInput {
    pub variant_id: Option<String>,
    pub project_id: String,
}

/// 更新实验入参（未传字段保持原值）。
#[derive(Debug, Clone, Default)]
pub struct UpdateExperimentInput {
    pub experiment_name: Option<String>,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub status: Option<String>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
}

/// 记录实验结果入参。
#[derive(Debug, Clone)]
pub struct CreateResultInput {
    pub experiment_id: String,
    pub result_summary: Option<String>,
    pub statistical_result_json: Option<String>,
    pub limitations: Option<String>,
    pub conclusion: Option<String>,
}

// ---------------------------------------------------------------------------
// 服务
// ---------------------------------------------------------------------------

/// 创作实验域用例服务。
pub struct ExperimentService<R, A>
where
    R: ExperimentRepository,
    A: ExperimentAuditPort,
{
    repo: R,
    audit: A,
}

impl<R, A> ExperimentService<R, A>
where
    R: ExperimentRepository,
    A: ExperimentAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(repo: R, audit: A) -> Self {
        Self { repo, audit }
    }

    /// 列出实验，可按状态过滤。
    pub async fn list_experiments(
        &self,
        status: Option<&str>,
        trace: &TraceId,
    ) -> Result<Vec<ExperimentRecord>, AppError> {
        let _ = trace;
        self.repo.list_experiments(status).await
    }

    /// 读取实验详情（主记录 + 分组 / 项目 / 指标）。
    pub async fn get_experiment(
        &self,
        id: &str,
        trace: &TraceId,
    ) -> Result<ExperimentDetail, AppError> {
        let experiment = self
            .repo
            .find_experiment(id)
            .await?
            .ok_or_else(|| not_found("实验不存在", trace))?;
        self.load_detail(experiment).await
    }

    /// 创建实验，并随实验落分组与评价指标。
    pub async fn create_experiment(
        &self,
        input: CreateExperimentRequest,
        trace: &TraceId,
    ) -> Result<ExperimentDetail, AppError> {
        let experiment_name =
            require_text("experiment_name", &input.experiment_name, TEXT_MAX, trace)?;
        let experiment_type = parse_experiment_type(&input.experiment_type, trace)?;
        let status = match input.status {
            Some(raw) => parse_experiment_status(&raw, trace)?,
            None => ExperimentStatus::Draft,
        };
        let objective = optional_text(input.objective, trace)?;
        let hypothesis = optional_text(input.hypothesis, trace)?;
        let start_at = optional_text(input.start_at, trace)?;
        let end_at = optional_text(input.end_at, trace)?;

        let now = current_timestamp_iso();
        let new_experiment = NewExperiment {
            id: new_uuid(),
            experiment_name,
            objective,
            hypothesis,
            experiment_type,
            status,
            start_at,
            end_at,
            created_at: now.clone(),
        };
        let experiment = self.repo.create_experiment(&new_experiment).await?;

        let mut variants = Vec::with_capacity(input.variants.len());
        for variant_input in input.variants {
            let variant_name =
                require_text("variant_name", &variant_input.variant_name, TEXT_MAX, trace)?;
            let variant_type = parse_variant_type(&variant_input.variant_type, trace)?;
            let variable_configuration_json =
                optional_text(variant_input.variable_configuration_json, trace)?;
            let new_variant = NewExperimentVariant {
                id: new_uuid(),
                experiment_id: experiment.id.clone(),
                variant_name,
                variant_type,
                variable_configuration_json,
            };
            let variant = self.repo.create_variant(&new_variant).await?;
            variants.push(variant);
        }

        let mut metrics = Vec::with_capacity(input.metrics.len());
        for metric_input in input.metrics {
            let metric_code =
                require_text("metric_code", &metric_input.metric_code, TEXT_MAX, trace)?;
            let evaluation_method = optional_text(metric_input.evaluation_method, trace)?;
            let new_metric = NewExperimentMetric {
                id: new_uuid(),
                experiment_id: experiment.id.clone(),
                metric_code,
                evaluation_method,
            };
            let metric = self.repo.add_metric(&new_metric).await?;
            metrics.push(metric);
        }

        self.record_audit(
            "experiment",
            "experiment.create",
            &experiment.id,
            Some(json!({
                "experiment_name": experiment.experiment_name,
                "experiment_type": experiment.experiment_type.as_str(),
                "variants": variants.len(),
                "metrics": metrics.len(),
            })),
            trace,
        )
        .await?;

        let projects = self.repo.list_projects(&experiment.id).await?;
        Ok(ExperimentDetail {
            experiment,
            variants,
            projects,
            metrics,
        })
    }

    /// 更新实验可变字段（不覆盖审计与历史分组 / 项目 / 指标）。
    pub async fn update_experiment(
        &self,
        id: &str,
        input: UpdateExperimentInput,
        trace: &TraceId,
    ) -> Result<ExperimentRecord, AppError> {
        let existing = self
            .repo
            .find_experiment(id)
            .await?
            .ok_or_else(|| not_found("实验不存在", trace))?;

        let status = match input.status {
            Some(raw) => Some(parse_experiment_status(&raw, trace)?),
            None => None,
        };
        let update = ExperimentUpdate {
            experiment_name: optional_text(input.experiment_name, trace)?,
            objective: optional_text(input.objective, trace)?,
            hypothesis: optional_text(input.hypothesis, trace)?,
            status,
            start_at: optional_text(input.start_at, trace)?,
            end_at: optional_text(input.end_at, trace)?,
        };
        let now = current_timestamp_iso();
        let affected = self.repo.update_experiment(id, &update, &now).await?;
        if affected == 0 {
            return Err(not_found("实验不存在", trace));
        }

        self.record_audit(
            "experiment",
            "experiment.update",
            id,
            Some(json!({ "experiment_name": existing.experiment_name })),
            trace,
        )
        .await?;

        self.repo
            .find_experiment(id)
            .await?
            .ok_or_else(|| not_found("实验不存在", trace))
    }

    /// 把项目挂接到实验（服务侧能力；UNIQUE(experiment_id, project_id) 冲突由仓储映射）。
    pub async fn add_project(
        &self,
        experiment_id: &str,
        input: AddProjectInput,
        trace: &TraceId,
    ) -> Result<domain::experiments::ExperimentProjectRecord, AppError> {
        self.repo
            .find_experiment(experiment_id)
            .await?
            .ok_or_else(|| not_found("实验不存在", trace))?;
        let project_id = require_text("project_id", &input.project_id, TEXT_MAX, trace)?;

        let new_project = NewExperimentProject {
            id: new_uuid(),
            experiment_id: experiment_id.to_owned(),
            variant_id: optional_text(input.variant_id, trace)?,
            project_id,
        };
        let project = self.repo.add_project(&new_project).await?;

        self.record_audit(
            "experiment_project",
            "experiment.project.add",
            &project.id,
            Some(json!({ "experiment_id": experiment_id, "project_id": project.project_id })),
            trace,
        )
        .await?;

        Ok(project)
    }

    /// 记录实验结果：结论须带样本范围与局限；统计结果缺失以 NULL 承载，不伪造。
    pub async fn create_result(
        &self,
        input: CreateResultInput,
        trace: &TraceId,
    ) -> Result<domain::experiments::ExperimentResultRecord, AppError> {
        let experiment = self
            .repo
            .find_experiment(&input.experiment_id)
            .await?
            .ok_or_else(|| not_found("实验不存在", trace))?;

        let result_summary = optional_text(input.result_summary, trace)?;
        let statistical_result_json = optional_text(input.statistical_result_json, trace)?;
        let limitations = optional_text(input.limitations, trace)?;
        let conclusion = optional_text(input.conclusion, trace)?;

        // 结论一旦给出，必须同时记录样本范围与局限；不把观察性比较写成因果结论。
        if conclusion.is_some() && limitations.is_none() {
            return Err(validation_failed(
                "limitations",
                "给出结论时必须记录样本范围与局限",
                trace,
            ));
        }

        let now = current_timestamp_iso();
        let new_result = NewExperimentResult {
            id: new_uuid(),
            experiment_id: experiment.id.clone(),
            result_summary,
            statistical_result_json,
            limitations,
            conclusion,
            created_at: now,
        };
        let result = self.repo.create_result(&new_result).await?;

        self.record_audit(
            "experiment_result",
            "experiment.result.create",
            &result.id,
            Some(json!({ "experiment_id": experiment.id })),
            trace,
        )
        .await?;

        Ok(result)
    }

    async fn load_detail(
        &self,
        experiment: ExperimentRecord,
    ) -> Result<ExperimentDetail, AppError> {
        let variants = self.repo.list_variants(&experiment.id).await?;
        let projects = self.repo.list_projects(&experiment.id).await?;
        let metrics = self.repo.list_metrics(&experiment.id).await?;
        Ok(ExperimentDetail {
            experiment,
            variants,
            projects,
            metrics,
        })
    }

    async fn record_audit(
        &self,
        resource_type: &str,
        action: &str,
        resource_id: &str,
        after: Option<serde_json::Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    resource_type,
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

fn parse_experiment_type(value: &str, trace: &TraceId) -> Result<ExperimentType, AppError> {
    ExperimentType::from_code(value.trim())
        .ok_or_else(|| validation_failed("experiment_type", "实验类型不合法", trace))
}

fn parse_experiment_status(value: &str, trace: &TraceId) -> Result<ExperimentStatus, AppError> {
    ExperimentStatus::from_code(value.trim())
        .ok_or_else(|| validation_failed("status", "实验状态不合法", trace))
}

fn parse_variant_type(value: &str, trace: &TraceId) -> Result<VariantType, AppError> {
    VariantType::from_code(value.trim())
        .ok_or_else(|| validation_failed("variant_type", "分组类型不合法", trace))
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
