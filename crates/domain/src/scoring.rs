//! 评分域模型、状态枚举与仓储端口（docs/04 §5.7；docs/13 §2–§6）。
//!
//! 本模块只承载领域实体、状态、列表条件与仓储端口；不出现 SQL、运行时或 IPC 类型
//! （docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。
//!
//! 口径要点：
//! - 评分模型必须版本化；正式版本不可变，维度 / 权重 / 评分标准修改必须创建新版本；
//! - 维度权重之和必须等于 1（容差 1e-9），权重非负；
//! - 必需维度缺失时总分 NULL，不按剩余维度私自放大权重；
//! - 人工调整生成新的评分运行，原评分结果保留不覆盖；
//! - 评分结果绑定模型版本与对象版本，并记录评分方式与评分人（AI / 人工来源）。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 评分模型类别（docs/13 §2.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ModelCategory {
    /// 选题评分模型。
    Topic,
    /// 文案评分模型。
    Script,
    /// 分镜评分模型。
    Storyboard,
    /// 成片评分模型。
    Video,
    /// 营销传播评分模型。
    Marketing,
    /// 动态组合模型（物化为一个模型版本）。
    Composite,
}

impl ModelCategory {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[
        Self::Topic,
        Self::Script,
        Self::Storyboard,
        Self::Video,
        Self::Marketing,
        Self::Composite,
    ];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Topic => "topic",
            Self::Script => "script",
            Self::Storyboard => "storyboard",
            Self::Video => "video",
            Self::Marketing => "marketing",
            Self::Composite => "composite",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "topic" => Some(Self::Topic),
            "script" => Some(Self::Script),
            "storyboard" => Some(Self::Storyboard),
            "video" => Some(Self::Video),
            "marketing" => Some(Self::Marketing),
            "composite" => Some(Self::Composite),
            _ => None,
        }
    }
}

/// 模型 / 模型版本生命周期状态（docs/13 §6.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ModelStatus {
    /// 草稿（未启用）。
    Draft,
    /// 启用中。
    Enabled,
    /// 已停用。
    Disabled,
    /// 已归档。
    Archived,
}

impl ModelStatus {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[
        Self::Draft,
        Self::Enabled,
        Self::Disabled,
        Self::Archived,
    ];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
            Self::Archived => "archived",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "enabled" => Some(Self::Enabled),
            "disabled" => Some(Self::Disabled),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

/// 评分对象类型（docs/13 §2.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TargetType {
    /// 选题。
    Topic,
    /// 文案。
    Script,
    /// 分镜。
    Storyboard,
    /// 成片。
    Video,
    /// 营销传播。
    Marketing,
}

impl TargetType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Topic => "topic",
            Self::Script => "script",
            Self::Storyboard => "storyboard",
            Self::Video => "video",
            Self::Marketing => "marketing",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "topic" => Some(Self::Topic),
            "script" => Some(Self::Script),
            "storyboard" => Some(Self::Storyboard),
            "video" => Some(Self::Video),
            "marketing" => Some(Self::Marketing),
            _ => None,
        }
    }
}

/// 评分运行状态（docs/13 §4.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EvaluationStatus {
    /// 已创建，尚未开始。
    Pending,
    /// 评分执行中。
    Running,
    /// 全部必需维度完成并计算总分。
    Completed,
    /// 部分维度完成或证据缺失已标注；总分按 §5.3 规则处理。
    Partial,
    /// 校验或执行失败，无有效结果。
    Failed,
    /// 用户取消。
    Cancelled,
}

impl EvaluationStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Partial => "partial",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "running" => Some(Self::Running),
            "completed" => Some(Self::Completed),
            "partial" => Some(Self::Partial),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// 评分方法（docs/13 §4.1）；同时承载 AI / 人工 / 混合来源标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ScoringMethod {
    /// 人工按评分标准打分。
    RubricManual,
    /// AI 按 Skill 与评分标准打分，人工审核。
    AiAssisted,
    /// 人工与 AI 各打一次或分工打分，系统合并并记录差异。
    Hybrid,
    /// 由明确规则或数据计算，不依赖模型判断。
    Deterministic,
}

impl ScoringMethod {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RubricManual => "rubric_manual",
            Self::AiAssisted => "ai_assisted",
            Self::Hybrid => "hybrid",
            Self::Deterministic => "deterministic",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "rubric_manual" => Some(Self::RubricManual),
            "ai_assisted" => Some(Self::AiAssisted),
            "hybrid" => Some(Self::Hybrid),
            "deterministic" => Some(Self::Deterministic),
            _ => None,
        }
    }
}

/// 置信度（docs/13 §5.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ConfidenceLevel {
    /// 高。
    High,
    /// 中。
    Medium,
    /// 低。
    Low,
}

impl ConfidenceLevel {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "high" => Some(Self::High),
            "medium" => Some(Self::Medium),
            "low" => Some(Self::Low),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 持久化记录
// ---------------------------------------------------------------------------

/// 评分模型记录（docs/04 §5.7 `scoring_models`）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringModelRecord {
    pub id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_category: ModelCategory,
    pub description: Option<String>,
    pub applicable_scope: Option<String>,
    pub status: ModelStatus,
    pub created_at: String,
}

/// 评分模型版本记录（docs/04 §5.7 `scoring_model_versions`）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringModelVersionRecord {
    pub id: String,
    pub scoring_model_id: String,
    pub version_number: i32,
    pub version_status: ModelStatus,
    pub effective_from: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 评分维度记录（docs/04 §5.7 `scoring_dimensions`）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringDimensionRecord {
    pub id: String,
    pub dimension_code: String,
    pub dimension_name: String,
    pub description: Option<String>,
    pub parent_dimension_id: Option<String>,
}

/// 模型 ↔ 维度配置记录（docs/04 §5.7 `scoring_model_dimensions`）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringModelDimensionRecord {
    pub id: String,
    pub model_version_id: String,
    pub dimension_id: String,
    pub weight: f64,
    pub scoring_method: ScoringMethod,
    pub evaluation_rules_json: Option<String>,
    pub sort_order: i32,
}

/// 评分运行记录（docs/04 §5.7 `scoring_runs`）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringRunRecord {
    pub id: String,
    pub project_id: String,
    pub target_type: TargetType,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub model_version_id: String,
    /// 总分；必需维度缺失时为 `None`（不填 0、不伪造）。
    pub total_score: Option<f64>,
    pub evaluation_status: EvaluationStatus,
    pub evidence_coverage: Option<f64>,
    pub scoring_method: ScoringMethod,
    pub scored_by: Option<String>,
    /// 人工调整来源运行 ID；原 AI 评分保留不覆盖。
    pub source_run_id: Option<String>,
    pub created_at: String,
}

/// 评分明细记录（docs/04 §5.7 `scoring_items`）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringItemRecord {
    pub id: String,
    pub scoring_run_id: String,
    pub dimension_id: String,
    pub score: f64,
    pub weight: f64,
    pub weighted_score: Option<f64>,
    pub explanation: Option<String>,
    pub confidence_level: Option<ConfidenceLevel>,
    pub improvement_suggestion: Option<String>,
}

/// 评分 ↔ 证据关联记录（docs/04 §5.7 `scoring_evidence_links`）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringEvidenceLinkRecord {
    pub id: String,
    pub scoring_item_id: String,
    pub evidence_id: String,
    pub relevance_note: Option<String>,
}

/// 评分模型实验记录（docs/04 §5.7 `scoring_model_experiments`；docs/13 §6.2）。
#[derive(Debug, Clone, Serialize)]
pub struct ScoringModelExperimentRecord {
    pub id: String,
    pub model_version_id: String,
    pub experiment_name: String,
    pub hypothesis: Option<String>,
    pub test_method: Option<String>,
    pub experiment_result: Option<String>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// 新建命令（仓储端口入参）
// ---------------------------------------------------------------------------

/// 新建评分模型。
#[derive(Debug, Clone)]
pub struct NewScoringModel {
    pub id: String,
    pub model_code: String,
    pub model_name: String,
    pub model_category: ModelCategory,
    pub description: Option<String>,
    pub applicable_scope: Option<String>,
    pub created_at: String,
}

/// 新建模型版本。
#[derive(Debug, Clone)]
pub struct NewScoringModelVersion {
    pub id: String,
    pub scoring_model_id: String,
    pub version_number: i32,
    pub effective_from: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 新建评分维度。
#[derive(Debug, Clone)]
pub struct NewScoringDimension {
    pub id: String,
    pub dimension_code: String,
    pub dimension_name: String,
    pub description: Option<String>,
    pub parent_dimension_id: Option<String>,
}

/// 新建模型 ↔ 维度配置。
#[derive(Debug, Clone)]
pub struct NewScoringModelDimension {
    pub id: String,
    pub model_version_id: String,
    pub dimension_id: String,
    pub weight: f64,
    pub scoring_method: ScoringMethod,
    pub evaluation_rules_json: Option<String>,
    pub sort_order: i32,
}

/// 新建评分运行。
#[derive(Debug, Clone)]
pub struct NewScoringRun {
    pub id: String,
    pub project_id: String,
    pub target_type: TargetType,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub model_version_id: String,
    pub evaluation_status: EvaluationStatus,
    pub evidence_coverage: Option<f64>,
    pub scoring_method: ScoringMethod,
    pub scored_by: Option<String>,
    pub source_run_id: Option<String>,
    pub created_at: String,
}

/// 新建评分明细。
#[derive(Debug, Clone)]
pub struct NewScoringItem {
    pub id: String,
    pub scoring_run_id: String,
    pub dimension_id: String,
    pub score: f64,
    pub weight: f64,
    pub weighted_score: Option<f64>,
    pub explanation: Option<String>,
    pub confidence_level: Option<ConfidenceLevel>,
    pub improvement_suggestion: Option<String>,
}

/// 新建评分 ↔ 证据关联。
#[derive(Debug, Clone)]
pub struct NewScoringEvidenceLink {
    pub id: String,
    pub scoring_item_id: String,
    pub evidence_id: String,
    pub relevance_note: Option<String>,
}

/// 新建评分模型实验。
#[derive(Debug, Clone)]
pub struct NewScoringExperiment {
    pub id: String,
    pub model_version_id: String,
    pub experiment_name: String,
    pub hypothesis: Option<String>,
    pub test_method: Option<String>,
    pub experiment_result: Option<String>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// 仓储端口
// ---------------------------------------------------------------------------

/// 评分模型 / 版本 / 维度配置仓储端口。
#[allow(async_fn_in_trait)]
pub trait ScoringModelRepository: Send + Sync {
    /// 插入一条评分模型并返回落库记录。
    async fn create_model(
        &self,
        model: &NewScoringModel,
    ) -> Result<ScoringModelRecord, AppError>;

    /// 按 ID 查询模型；不存在返回 `Ok(None)`。
    async fn find_model(&self, id: &str) -> Result<Option<ScoringModelRecord>, AppError>;

    /// 列出全部模型，按编码排序。
    async fn list_models(&self) -> Result<Vec<ScoringModelRecord>, AppError>;

    /// 插入一条模型版本并返回落库记录。
    async fn create_version(
        &self,
        version: &NewScoringModelVersion,
    ) -> Result<ScoringModelVersionRecord, AppError>;

    /// 按 ID 查询版本；不存在返回 `Ok(None)`。
    async fn find_version(
        &self,
        id: &str,
    ) -> Result<Option<ScoringModelVersionRecord>, AppError>;

    /// 按模型列出版本，版本号升序。
    async fn list_versions(
        &self,
        model_id: &str,
    ) -> Result<Vec<ScoringModelVersionRecord>, AppError>;

    /// 更新版本生命周期状态（启用 / 停用 / 归档；维度与权重不允许变更）。
    /// 返回受影响行数（0 表示版本不存在）。
    async fn update_version_status(
        &self,
        id: &str,
        status: ModelStatus,
    ) -> Result<u32, AppError>;

    /// 按维度编码查询维度；不存在返回 `Ok(None)`。
    async fn find_dimension(
        &self,
        code: &str,
    ) -> Result<Option<ScoringDimensionRecord>, AppError>;

    /// 插入一条维度并返回落库记录。
    async fn create_dimension(
        &self,
        dimension: &NewScoringDimension,
    ) -> Result<ScoringDimensionRecord, AppError>;

    /// 按版本列出维度配置，按 `sort_order` 升序。
    async fn list_version_dimensions(
        &self,
        version_id: &str,
    ) -> Result<Vec<ScoringModelDimensionRecord>, AppError>;

    /// 插入一条模型 ↔ 维度配置。
    async fn add_version_dimension(
        &self,
        dimension: &NewScoringModelDimension,
    ) -> Result<(), AppError>;
}

/// 评分运行 / 明细 / 证据关联 / 实验仓储端口。
#[allow(async_fn_in_trait)]
pub trait ScoringRunRepository: Send + Sync {
    /// 插入一条评分运行并返回落库记录。
    async fn create_run(
        &self,
        run: &NewScoringRun,
    ) -> Result<ScoringRunRecord, AppError>;

    /// 按 ID 查询评分运行；不存在返回 `Ok(None)`。
    async fn find_run(&self, id: &str) -> Result<Option<ScoringRunRecord>, AppError>;

    /// 按项目（可空对象类型 / 对象 ID 过滤）列出评分运行，最新在前。
    async fn list_runs(
        &self,
        project_id: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
    ) -> Result<Vec<ScoringRunRecord>, AppError>;

    /// 回写总分、状态与证据覆盖度（总分可空；必需维度缺失时为 `None`）。
    async fn update_run_result(
        &self,
        id: &str,
        total_score: Option<f64>,
        status: EvaluationStatus,
        evidence_coverage: Option<f64>,
    ) -> Result<(), AppError>;

    /// 插入一条评分明细并返回落库记录。
    async fn add_item(
        &self,
        item: &NewScoringItem,
    ) -> Result<ScoringItemRecord, AppError>;

    /// 按运行列出明细，按维度配置排序。
    async fn list_items(&self, run_id: &str) -> Result<Vec<ScoringItemRecord>, AppError>;

    /// 插入一条评分 ↔ 证据关联并返回落库记录。
    async fn add_evidence_link(
        &self,
        link: &NewScoringEvidenceLink,
    ) -> Result<ScoringEvidenceLinkRecord, AppError>;

    /// 按明细列出证据关联。
    async fn list_evidence_links(
        &self,
        item_id: &str,
    ) -> Result<Vec<ScoringEvidenceLinkRecord>, AppError>;

    /// 插入一条模型实验并返回落库记录。
    async fn create_experiment(
        &self,
        experiment: &NewScoringExperiment,
    ) -> Result<ScoringModelExperimentRecord, AppError>;

    /// 按版本列出实验，最新在前。
    async fn list_experiments(
        &self,
        version_id: &str,
    ) -> Result<Vec<ScoringModelExperimentRecord>, AppError>;
}

/// 评分域审计写入端口（与其他域一致：追加写一条审计记录，快照脱敏由适配器负责）。
#[allow(async_fn_in_trait)]
pub trait ScoringAuditPort {
    /// 追加写一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
