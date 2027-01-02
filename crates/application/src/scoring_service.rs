//! 评分域用例服务（模型 / 版本 / 维度 / 运行 / 明细 / 证据关联 / 实验）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加（docs/06 §5.3）。
//! 本层不写 SQL、不接触运行时；错误口径：校验失败 `VALIDATION_FAILED`；记录不存在
//! `NOT_FOUND`；唯一 / 外键冲突 `CONFLICT` / `PRECONDITION_FAILED`（均为 shared 冻结错误码，
//! 不新增码）。
//!
//! 领域规则（docs/13）：
//! - 维度权重之和必须等于 1（容差 1e-9），权重非负；
//! - 必需维度缺失时总分 `None`、状态 `partial`，不按剩余维度放大权重；
//! - 加权分 `score × weight`（保留 3 位小数），总分 `Σ weighted_score`（保留 2 位小数），
//!   由服务端计算，不由 AI / 人工自报；
//! - 人工调整生成新的评分运行，原评分结果保留不覆盖；
//! - 正式模型版本不可变：修改维度 / 权重 / 标准必须创建新版本。

use domain::scoring::{
    ConfidenceLevel, EvaluationStatus, ModelCategory, ModelStatus, NewScoringDimension,
    NewScoringEvidenceLink, NewScoringExperiment, NewScoringItem, NewScoringModel,
    NewScoringModelDimension, NewScoringModelVersion, NewScoringRun, ScoringAuditPort,
    ScoringDimensionRecord, ScoringEvidenceLinkRecord, ScoringItemRecord, ScoringMethod,
    ScoringModelDimensionRecord, ScoringModelExperimentRecord, ScoringModelRecord,
    ScoringModelRepository, ScoringModelVersionRecord, ScoringRunRecord, ScoringRunRepository,
    TargetType,
};
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 权重和容差（docs/13 §3.1：±0.0001；本卡按任务卡冻结为 1e-9）。
const WEIGHT_TOLERANCE: f64 = 1e-9;
/// 文本字段最大长度。
const TEXT_MAX: usize = 500;

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建评分模型入参。
#[derive(Debug, Clone)]
pub struct CreateScoringModelInput {
    pub model_code: String,
    pub model_name: String,
    pub model_category: String,
    pub description: Option<String>,
    pub applicable_scope: Option<String>,
    pub created_by: Option<String>,
}

/// 模型版本维度配置入参。
#[derive(Debug, Clone)]
pub struct VersionDimensionInput {
    pub dimension_code: String,
    pub dimension_name: String,
    pub weight: f64,
    pub scoring_method: String,
    pub evaluation_rules_json: Option<String>,
    pub sort_order: i32,
}

/// 创建模型版本入参（含维度、权重与评分标准）。
#[derive(Debug, Clone)]
pub struct CreateModelVersionInput {
    pub scoring_model_id: String,
    pub dimensions: Vec<VersionDimensionInput>,
    pub created_by: Option<String>,
}

/// 创建评分运行入参（绑定对象版本与模型版本）。
#[derive(Debug, Clone)]
pub struct CreateScoringRunInput {
    pub project_id: String,
    pub target_type: String,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub model_version_id: String,
    pub scoring_method: String,
    pub scored_by: Option<String>,
    pub source_run_id: Option<String>,
}

/// 执行评分时的单条明细入参。
#[derive(Debug, Clone)]
pub struct ExecuteItemInput {
    pub dimension_code: String,
    pub score: f64,
    pub explanation: Option<String>,
    pub confidence_level: Option<String>,
    pub improvement_suggestion: Option<String>,
    pub evidence_ids: Vec<String>,
}

/// 执行评分运行入参（人工 / AI / 混合入口）。
#[derive(Debug, Clone)]
pub struct ExecuteScoringRunInput {
    pub run_id: String,
    pub items: Vec<ExecuteItemInput>,
}

/// 创建模型实验入参。
#[derive(Debug, Clone)]
pub struct CreateExperimentInput {
    pub model_version_id: String,
    pub experiment_name: String,
    pub hypothesis: Option<String>,
    pub test_method: Option<String>,
    pub experiment_result: Option<String>,
}

/// 评分运行明细（运行 + 明细 + 证据关联）。
#[derive(Debug, Clone)]
pub struct ScoringRunDetail {
    pub run: ScoringRunRecord,
    pub items: Vec<ScoringItemRecord>,
    pub links: Vec<ScoringEvidenceLinkRecord>,
}

/// 模型版本详情（版本 + 维度配置）。
#[derive(Debug, Clone)]
pub struct ScoringVersionDetail {
    pub version: ScoringModelVersionRecord,
    pub dimensions: Vec<ScoringModelDimensionRecord>,
}

// ---------------------------------------------------------------------------
// 服务
// ---------------------------------------------------------------------------

/// 评分域用例服务。
pub struct ScoringService<Models, Runs, Audit> {
    models: Models,
    runs: Runs,
    audit: Audit,
}

impl<Models, Runs, Audit> ScoringService<Models, Runs, Audit>
where
    Models: ScoringModelRepository,
    Runs: ScoringRunRepository,
    Audit: ScoringAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(models: Models, runs: Runs, audit: Audit) -> Self {
        Self {
            models,
            runs,
            audit,
        }
    }

    /// 创建评分模型（初始 `draft`；模型版本另行创建）。
    pub async fn create_model(
        &self,
        input: CreateScoringModelInput,
        trace: &TraceId,
    ) -> Result<ScoringModelRecord, AppError> {
        let model_code = require_text("model_code", &input.model_code, TEXT_MAX, trace)?;
        let model_name = require_text("model_name", &input.model_name, TEXT_MAX, trace)?;
        let category = parse_category(&input.model_category, trace)?;
        let description = optional_text(input.description, trace)?;
        let applicable_scope = optional_text(input.applicable_scope, trace)?;

        let now = current_timestamp_iso();
        let new_model = NewScoringModel {
            id: new_uuid(),
            model_code,
            model_name,
            model_category: category,
            description,
            applicable_scope,
            created_at: now.clone(),
        };
        let model = self.models.create_model(&new_model).await?;

        self.record_audit(
            ActorType::User,
            "scoring.model.create",
            &model.id,
            Some(json!({ "model_code": model.model_code, "model_category": model.model_category.as_str() })),
            trace,
        )
        .await?;

        Ok(model)
    }

    /// 列出全部评分模型。
    pub async fn list_models(&self, trace: &TraceId) -> Result<Vec<ScoringModelRecord>, AppError> {
        let _ = trace;
        self.models.list_models().await
    }

    /// 读取模型版本详情（版本 + 维度配置）。
    pub async fn get_version_detail(
        &self,
        version_id: &str,
        trace: &TraceId,
    ) -> Result<ScoringVersionDetail, AppError> {
        let version = self
            .models
            .find_version(version_id)
            .await?
            .ok_or_else(|| not_found("模型版本不存在", trace))?;
        let dimensions = self.models.list_version_dimensions(&version.id).await?;
        Ok(ScoringVersionDetail {
            version,
            dimensions,
        })
    }

    /// 创建模型版本（含维度、权重与评分标准）；创建时校验权重和为 1。
    pub async fn create_version(
        &self,
        input: CreateModelVersionInput,
        trace: &TraceId,
    ) -> Result<ScoringModelVersionRecord, AppError> {
        let model_id = require_text("scoring_model_id", &input.scoring_model_id, TEXT_MAX, trace)?;
        let model = self
            .models
            .find_model(&model_id)
            .await?
            .ok_or_else(|| not_found("评分模型不存在", trace))?;

        if input.dimensions.is_empty() {
            return Err(validation_failed("dimensions", "至少配置一个维度", trace));
        }
        validate_weights(&input.dimensions, trace)?;

        let version_number = self.next_version_number(&model_id).await?;
        let now = current_timestamp_iso();
        let new_version = NewScoringModelVersion {
            id: new_uuid(),
            scoring_model_id: model_id.clone(),
            version_number,
            effective_from: None,
            created_by: input.created_by.clone(),
            created_at: now.clone(),
        };
        let version = self.models.create_version(&new_version).await?;

        for dim in input.dimensions.iter() {
            let dimension = self.ensure_dimension(dim, trace).await?;
            let method = parse_method(&dim.scoring_method, trace)?;
            let rules = optional_text(dim.evaluation_rules_json.clone(), trace)?;
            let new_config = NewScoringModelDimension {
                id: new_uuid(),
                model_version_id: version.id.clone(),
                dimension_id: dimension.id.clone(),
                weight: dim.weight,
                scoring_method: method,
                evaluation_rules_json: rules,
                sort_order: dim.sort_order,
            };
            self.models.add_version_dimension(&new_config).await?;
        }

        self.record_audit(
            ActorType::User,
            "scoring.model.version_create",
            &version.id,
            Some(json!({
                "scoring_model_id": model.id,
                "version_number": version.version_number,
                "dimensions": input.dimensions.len(),
            })),
            trace,
        )
        .await?;

        Ok(version)
    }

    /// 启用模型版本：校验权重和与维度标准；同模型旧启用版本同事务外停用（docs/13 §6.1）。
    pub async fn enable_version(
        &self,
        version_id: &str,
        trace: &TraceId,
    ) -> Result<ScoringModelVersionRecord, AppError> {
        let version = self
            .models
            .find_version(version_id)
            .await?
            .ok_or_else(|| not_found("模型版本不存在", trace))?;

        let configs = self.models.list_version_dimensions(&version.id).await?;
        if configs.is_empty() {
            return Err(validation_failed(
                "dimensions",
                "启用前必须配置维度与评分标准",
                trace,
            ));
        }
        validate_config_weights(&configs, trace)?;
        for config in &configs {
            let rules = config.evaluation_rules_json.clone().unwrap_or_default();
            if rules.trim().is_empty() {
                return Err(validation_failed(
                    "evaluation_rules_json",
                    "每个维度必须配置评分标准",
                    trace,
                ));
            }
        }

        let siblings = self.models.list_versions(&version.scoring_model_id).await?;
        for sibling in siblings {
            if sibling.version_status == ModelStatus::Enabled && sibling.id != version.id {
                self.models
                    .update_version_status(&sibling.id, ModelStatus::Disabled)
                    .await?;
            }
        }
        let affected = self
            .models
            .update_version_status(&version.id, ModelStatus::Enabled)
            .await?;
        if affected == 0 {
            return Err(not_found("模型版本不存在", trace));
        }
        let enabled = self
            .models
            .find_version(&version.id)
            .await?
            .ok_or_else(|| not_found("模型版本不存在", trace))?;

        self.record_audit(
            ActorType::User,
            "scoring.model.version_enable",
            &enabled.id,
            Some(json!({ "version_number": enabled.version_number })),
            trace,
        )
        .await?;

        Ok(enabled)
    }

    /// 创建评分运行（状态 `pending`；绑定对象版本与模型版本，历史运行不被覆盖）。
    pub async fn create_run(
        &self,
        input: CreateScoringRunInput,
        trace: &TraceId,
    ) -> Result<ScoringRunRecord, AppError> {
        let project_id = require_text("project_id", &input.project_id, TEXT_MAX, trace)?;
        let target_type = parse_target_type(&input.target_type, trace)?;
        let target_id = require_text("target_id", &input.target_id, TEXT_MAX, trace)?;
        let method = parse_method(&input.scoring_method, trace)?;

        let version = self
            .models
            .find_version(&input.model_version_id)
            .await?
            .ok_or_else(|| not_found("评分模型版本不存在", trace))?;

        if let Some(source_run_id) = &input.source_run_id {
            let source = self
                .runs
                .find_run(source_run_id)
                .await?
                .ok_or_else(|| not_found("来源评分运行不存在", trace))?;
            if source.model_version_id != version.id {
                return Err(validation_failed(
                    "source_run_id",
                    "人工调整必须基于同一模型版本",
                    trace,
                ));
            }
        }

        let now = current_timestamp_iso();
        let new_run = NewScoringRun {
            id: new_uuid(),
            project_id,
            target_type,
            target_id,
            target_version_id: input.target_version_id,
            model_version_id: version.id,
            evaluation_status: EvaluationStatus::Pending,
            evidence_coverage: None,
            scoring_method: method,
            scored_by: input.scored_by,
            source_run_id: input.source_run_id,
            created_at: now,
        };
        let run = self.runs.create_run(&new_run).await?;

        self.record_audit(
            actor_for_method(method),
            "scoring.run.create",
            &run.id,
            Some(json!({
                "target_type": run.target_type.as_str(),
                "target_id": run.target_id,
                "model_version_id": run.model_version_id,
                "source_run_id": run.source_run_id,
            })),
            trace,
        )
        .await?;

        Ok(run)
    }

    /// 执行评分：校验明细与分数范围，服务端计算加权分与总分；缺失维度总分 NULL。
    pub async fn execute_run(
        &self,
        input: ExecuteScoringRunInput,
        trace: &TraceId,
    ) -> Result<ScoringRunDetail, AppError> {
        let run = self
            .runs
            .find_run(&input.run_id)
            .await?
            .ok_or_else(|| not_found("评分运行不存在", trace))?;
        if matches!(
            run.evaluation_status,
            EvaluationStatus::Completed | EvaluationStatus::Partial | EvaluationStatus::Failed
        ) {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "评分运行已结束，不能重复执行",
                Some(json!({ "field": "run_id", "status": run.evaluation_status.as_str() })),
                trace.clone(),
            ));
        }

        let version = self
            .models
            .find_version(&run.model_version_id)
            .await?
            .ok_or_else(|| not_found("评分模型版本不存在", trace))?;
        let configs = self.models.list_version_dimensions(&version.id).await?;
        if configs.is_empty() {
            return Err(validation_failed(
                "dimensions",
                "模型版本尚未配置维度，无法评分",
                trace,
            ));
        }

        // 输入明细按维度编码解析并匹配到版本配置。
        let mut matched: Vec<MatchedItem> = Vec::with_capacity(input.items.len());
        let mut seen_dimensions: Vec<String> = Vec::new();
        for item in &input.items {
            let code = require_text("dimension_code", &item.dimension_code, TEXT_MAX, trace)?;
            let dimension = self
                .models
                .find_dimension(&code)
                .await?
                .ok_or_else(|| not_found("评分维度不存在", trace))?;
            let config = configs
                .iter()
                .find(|c| c.dimension_id == dimension.id)
                .ok_or_else(|| {
                    validation_failed("dimension_code", "该维度未配置在模型版本中", trace)
                })?;
            if !(0.0..=100.0).contains(&item.score) {
                return Err(validation_failed("score", "分数必须在 0–100 之间", trace));
            }
            if seen_dimensions.contains(&dimension.id) {
                return Err(validation_failed(
                    "dimension_code",
                    "同一维度重复打分",
                    trace,
                ));
            }
            seen_dimensions.push(dimension.id.clone());
            matched.push(MatchedItem {
                dimension,
                config: config.clone(),
                score: item.score,
                explanation: item.explanation.clone(),
                confidence_level: parse_confidence(item.confidence_level.as_deref(), trace)?,
                improvement_suggestion: item.improvement_suggestion.clone(),
                evidence_ids: item.evidence_ids.clone(),
            });
        }

        let configured: Vec<&ScoringModelDimensionRecord> = configs.iter().collect();
        let missing: Vec<&ScoringModelDimensionRecord> = configured
            .iter()
            .filter(|c| !seen_dimensions.contains(&c.dimension_id))
            .copied()
            .collect();

        // 计算加权分与总分；必需维度缺失时总分保持 NULL（docs/13 §5.3）。
        let mut total_weighted: f64 = 0.0;
        let mut persisted_items: Vec<ScoringItemRecord> = Vec::with_capacity(matched.len());
        for item in &matched {
            let weighted = round_3(item.score * item.config.weight);
            total_weighted += weighted;
            let new_item = NewScoringItem {
                id: new_uuid(),
                scoring_run_id: run.id.clone(),
                dimension_id: item.dimension.id.clone(),
                score: item.score,
                weight: item.config.weight,
                weighted_score: Some(weighted),
                explanation: item.explanation.clone(),
                confidence_level: item.confidence_level,
                improvement_suggestion: item.improvement_suggestion.clone(),
            };
            persisted_items.push(self.runs.add_item(&new_item).await?);
        }

        let (total_score, status) = if missing.is_empty() {
            (Some(round_2(total_weighted)), EvaluationStatus::Completed)
        } else {
            (None, EvaluationStatus::Partial)
        };

        // 证据覆盖度：已评维度中“有至少一条证据”的权重占比（docs/13 §4.4 建议口径）。
        let mut links: Vec<ScoringEvidenceLinkRecord> = Vec::new();
        for persisted in &persisted_items {
            for evidence_id in matched
                .iter()
                .find(|m| m.dimension.id == persisted.dimension_id)
                .map(|m| m.evidence_ids.clone())
                .unwrap_or_default()
            {
                let evidence_id = require_text("evidence_id", &evidence_id, TEXT_MAX, trace)?;
                let new_link = NewScoringEvidenceLink {
                    id: new_uuid(),
                    scoring_item_id: persisted.id.clone(),
                    evidence_id,
                    relevance_note: None,
                };
                links.push(self.runs.add_evidence_link(&new_link).await?);
            }
        }
        let evidence_coverage = evidence_coverage(&persisted_items, &links);

        self.runs
            .update_run_result(&run.id, total_score, status, evidence_coverage)
            .await?;
        let updated_run = self
            .runs
            .find_run(&run.id)
            .await?
            .ok_or_else(|| not_found("评分运行不存在", trace))?;

        self.record_audit(
            actor_for_method(run.scoring_method),
            "scoring.run.execute",
            &updated_run.id,
            Some(json!({
                "evaluation_status": updated_run.evaluation_status.as_str(),
                "total_score": total_score,
                "items": persisted_items.len(),
                "missing_dimensions": missing.len(),
            })),
            trace,
        )
        .await?;

        Ok(ScoringRunDetail {
            run: updated_run,
            items: persisted_items,
            links,
        })
    }

    /// 按 ID 读取评分运行明细。
    pub async fn get_run(
        &self,
        run_id: &str,
        trace: &TraceId,
    ) -> Result<ScoringRunDetail, AppError> {
        let run = self
            .runs
            .find_run(run_id)
            .await?
            .ok_or_else(|| not_found("评分运行不存在", trace))?;
        let items = self.runs.list_items(&run.id).await?;
        let mut links = Vec::new();
        for item in &items {
            links.extend(self.runs.list_evidence_links(&item.id).await?);
        }
        Ok(ScoringRunDetail { run, items, links })
    }

    /// 按项目（可空对象类型 / 对象 ID 过滤）列出评分运行，最新在前。
    pub async fn list_runs(
        &self,
        project_id: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
        trace: &TraceId,
    ) -> Result<Vec<ScoringRunRecord>, AppError> {
        let _ = trace;
        self.runs
            .list_runs(project_id, target_type, target_id)
            .await
    }

    /// 比较同一对象两次评分（不同版本或不同模型版本）；返回左右两份明细。
    pub async fn compare(
        &self,
        left_run_id: &str,
        right_run_id: &str,
        trace: &TraceId,
    ) -> Result<(ScoringRunDetail, ScoringRunDetail), AppError> {
        let left = self.get_run(left_run_id, trace).await?;
        let right = self.get_run(right_run_id, trace).await?;
        if left.run.target_id != right.run.target_id {
            return Err(validation_failed(
                "right_run_id",
                "只能比较同一评分对象的两次运行",
                trace,
            ));
        }
        Ok((left, right))
    }

    /// 记录模型实验（实验结论不直接修改正在使用的模型版本，docs/13 §6.2）。
    pub async fn create_experiment(
        &self,
        input: CreateExperimentInput,
        trace: &TraceId,
    ) -> Result<ScoringModelExperimentRecord, AppError> {
        let version = self
            .models
            .find_version(&input.model_version_id)
            .await?
            .ok_or_else(|| not_found("评分模型版本不存在", trace))?;
        let experiment_name =
            require_text("experiment_name", &input.experiment_name, TEXT_MAX, trace)?;
        let now = current_timestamp_iso();
        let new_experiment = NewScoringExperiment {
            id: new_uuid(),
            model_version_id: version.id.clone(),
            experiment_name,
            hypothesis: optional_text(input.hypothesis, trace)?,
            test_method: optional_text(input.test_method, trace)?,
            experiment_result: optional_text(input.experiment_result, trace)?,
            created_at: now,
        };
        let experiment = self.runs.create_experiment(&new_experiment).await?;

        self.record_audit(
            ActorType::User,
            "scoring.experiment.create",
            &experiment.id,
            Some(json!({ "model_version_id": version.id })),
            trace,
        )
        .await?;

        Ok(experiment)
    }

    // ------------------------------------------------------------------
    // 内部辅助
    // ------------------------------------------------------------------

    async fn next_version_number(&self, model_id: &str) -> Result<i32, AppError> {
        let versions = self.models.list_versions(model_id).await?;
        let next = versions.iter().map(|v| v.version_number).max().unwrap_or(0) + 1;
        Ok(next)
    }

    async fn ensure_dimension(
        &self,
        dim: &VersionDimensionInput,
        trace: &TraceId,
    ) -> Result<ScoringDimensionRecord, AppError> {
        let code = require_text("dimension_code", &dim.dimension_code, TEXT_MAX, trace)?;
        if let Some(existing) = self.models.find_dimension(&code).await? {
            return Ok(existing);
        }
        let name = require_text("dimension_name", &dim.dimension_name, TEXT_MAX, trace)?;
        let new_dimension = NewScoringDimension {
            id: new_uuid(),
            dimension_code: code,
            dimension_name: name,
            description: None,
            parent_dimension_id: None,
        };
        self.models.create_dimension(&new_dimension).await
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
                    "scoring_run",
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

/// 执行时已匹配到版本配置的明细。
struct MatchedItem {
    dimension: ScoringDimensionRecord,
    config: ScoringModelDimensionRecord,
    score: f64,
    explanation: Option<String>,
    confidence_level: Option<ConfidenceLevel>,
    improvement_suggestion: Option<String>,
    evidence_ids: Vec<String>,
}

/// 证据覆盖度：已评维度中带证据维度的权重占比；无已评维度时为 `None`。
fn evidence_coverage(
    items: &[ScoringItemRecord],
    links: &[ScoringEvidenceLinkRecord],
) -> Option<f64> {
    let total_weight: f64 = items.iter().map(|i| i.weight).sum();
    if total_weight <= 0.0 {
        return None;
    }
    let linked_dimensions: Vec<String> = links
        .iter()
        .filter_map(|link| {
            items
                .iter()
                .find(|item| item.id == link.scoring_item_id)
                .map(|item| item.dimension_id.clone())
        })
        .collect();
    let linked_weight: f64 = items
        .iter()
        .filter(|item| linked_dimensions.contains(&item.dimension_id))
        .map(|item| item.weight)
        .sum();
    Some(round_2(linked_weight / total_weight))
}

// ---------------------------------------------------------------------------
// 校验辅助
// ---------------------------------------------------------------------------

fn validate_weights(dimensions: &[VersionDimensionInput], trace: &TraceId) -> Result<(), AppError> {
    let sum: f64 = dimensions.iter().map(|d| d.weight).sum();
    if dimensions.iter().any(|d| d.weight < 0.0) {
        return Err(validation_failed("weight", "权重不能为负数", trace));
    }
    if (sum - 1.0).abs() > WEIGHT_TOLERANCE {
        return Err(AppError::new(
            ErrorCode::VALIDATION_FAILED,
            "维度权重之和必须等于 1",
            Some(json!({ "field": "weight", "weight_sum": round_2(sum) })),
            trace.clone(),
        ));
    }
    Ok(())
}

fn validate_config_weights(
    configs: &[ScoringModelDimensionRecord],
    trace: &TraceId,
) -> Result<(), AppError> {
    let sum: f64 = configs.iter().map(|c| c.weight).sum();
    if configs.iter().any(|c| c.weight < 0.0) {
        return Err(validation_failed("weight", "权重不能为负数", trace));
    }
    if (sum - 1.0).abs() > WEIGHT_TOLERANCE {
        return Err(AppError::new(
            ErrorCode::VALIDATION_FAILED,
            "维度权重之和必须等于 1",
            Some(json!({ "field": "weight", "weight_sum": round_2(sum) })),
            trace.clone(),
        ));
    }
    Ok(())
}

fn parse_category(value: &str, trace: &TraceId) -> Result<ModelCategory, AppError> {
    ModelCategory::from_code(value.trim())
        .ok_or_else(|| validation_failed("model_category", "模型类别不合法", trace))
}

fn parse_target_type(value: &str, trace: &TraceId) -> Result<TargetType, AppError> {
    TargetType::from_code(value.trim())
        .ok_or_else(|| validation_failed("target_type", "评分对象类型不合法", trace))
}

fn parse_method(value: &str, trace: &TraceId) -> Result<ScoringMethod, AppError> {
    ScoringMethod::from_code(value.trim())
        .ok_or_else(|| validation_failed("scoring_method", "评分方法不合法", trace))
}

fn parse_confidence(
    value: Option<&str>,
    trace: &TraceId,
) -> Result<Option<ConfidenceLevel>, AppError> {
    match value {
        Some(raw) => ConfidenceLevel::from_code(raw.trim())
            .map(Some)
            .ok_or_else(|| validation_failed("confidence_level", "置信度不合法", trace)),
        None => Ok(None),
    }
}

fn actor_for_method(method: ScoringMethod) -> ActorType {
    match method {
        ScoringMethod::AiAssisted | ScoringMethod::Hybrid => ActorType::Ai,
        ScoringMethod::RubricManual | ScoringMethod::Deterministic => ActorType::User,
    }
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

fn round_3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

fn round_2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
