//! 创作实验域模型、状态枚举与仓储端口（docs/04 §5.10；docs/02 §11.5 EXP-001；docs/13 §6.2）。
//!
//! 本模块只承载领域实体、状态、列表条件与仓储端口；不出现 SQL、运行时或 IPC 类型
//! （docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。
//!
//! 口径要点：
//! - 实验类型区分严格随机实验 / 准实验 / 观察性比较；
//! - 实验结论必须记录样本范围与局限，不得把简单观察直接描述为因果结论；
//! - 统计结果为原始 JSON 文本，缺失以 NULL 承载，不伪造统计量；
//! - 实验组 / 对照组、参与项目、观察指标随实验追加，不覆盖历史实验记录。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 实验类型（docs/02 §11.5 EXP-001：严格实验 / 准实验 / 观察性比较）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ExperimentType {
    /// 严格随机对照实验。
    RandomizedExperiment,
    /// 准实验（非随机分组）。
    QuasiExperiment,
    /// 观察性比较。
    ObservationalComparison,
}

impl ExperimentType {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[
        Self::RandomizedExperiment,
        Self::QuasiExperiment,
        Self::ObservationalComparison,
    ];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RandomizedExperiment => "randomized_experiment",
            Self::QuasiExperiment => "quasi_experiment",
            Self::ObservationalComparison => "observational_comparison",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "randomized_experiment" => Some(Self::RandomizedExperiment),
            "quasi_experiment" => Some(Self::QuasiExperiment),
            "observational_comparison" => Some(Self::ObservationalComparison),
            _ => None,
        }
    }
}

/// 实验状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ExperimentStatus {
    /// 草稿。
    Draft,
    /// 进行中。
    Running,
    /// 已完成。
    Completed,
    /// 已归档。
    Archived,
}

impl ExperimentStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Archived => "archived",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "running" => Some(Self::Running),
            "completed" => Some(Self::Completed),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

/// 分组类型：实验组 / 对照组。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum VariantType {
    /// 实验组（干预组）。
    Treatment,
    /// 对照组。
    Control,
}

impl VariantType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Treatment => "treatment",
            Self::Control => "control",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "treatment" => Some(Self::Treatment),
            "control" => Some(Self::Control),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 持久化记录
// ---------------------------------------------------------------------------

/// 实验主记录（docs/04 §5.10 `experiments`）。
#[derive(Debug, Clone, Serialize)]
pub struct ExperimentRecord {
    pub id: String,
    pub experiment_name: String,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub experiment_type: ExperimentType,
    pub status: ExperimentStatus,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub created_at: String,
}

/// 实验组 / 对照组记录（docs/04 §5.10 `experiment_variants`）。
#[derive(Debug, Clone, Serialize)]
pub struct ExperimentVariantRecord {
    pub id: String,
    pub experiment_id: String,
    pub variant_name: String,
    pub variant_type: VariantType,
    pub variable_configuration_json: Option<String>,
}

/// 参与实验的项目记录（docs/04 §5.10 `experiment_projects`）。
#[derive(Debug, Clone, Serialize)]
pub struct ExperimentProjectRecord {
    pub id: String,
    pub experiment_id: String,
    pub variant_id: Option<String>,
    pub project_id: String,
}

/// 实验评价指标记录（docs/04 §5.10 `experiment_metrics`）。
#[derive(Debug, Clone, Serialize)]
pub struct ExperimentMetricRecord {
    pub id: String,
    pub experiment_id: String,
    pub metric_code: String,
    pub evaluation_method: Option<String>,
}

/// 实验结果记录（docs/04 §5.10 `experiment_results`）。
#[derive(Debug, Clone, Serialize)]
pub struct ExperimentResultRecord {
    pub id: String,
    pub experiment_id: String,
    pub result_summary: Option<String>,
    pub statistical_result_json: Option<String>,
    pub limitations: Option<String>,
    pub conclusion: Option<String>,
    pub created_at: String,
}

/// 实验详情（主记录 + 分组 / 项目 / 指标）。
#[derive(Debug, Clone, Serialize)]
pub struct ExperimentDetail {
    pub experiment: ExperimentRecord,
    pub variants: Vec<ExperimentVariantRecord>,
    pub projects: Vec<ExperimentProjectRecord>,
    pub metrics: Vec<ExperimentMetricRecord>,
}

// ---------------------------------------------------------------------------
// 新建命令（仓储端口入参）
// ---------------------------------------------------------------------------

/// 新建实验主记录。
#[derive(Debug, Clone)]
pub struct NewExperiment {
    pub id: String,
    pub experiment_name: String,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub experiment_type: ExperimentType,
    pub status: ExperimentStatus,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub created_at: String,
}

/// 新建实验组 / 对照组。
#[derive(Debug, Clone)]
pub struct NewExperimentVariant {
    pub id: String,
    pub experiment_id: String,
    pub variant_name: String,
    pub variant_type: VariantType,
    pub variable_configuration_json: Option<String>,
}

/// 新建参与项目关联。
#[derive(Debug, Clone)]
pub struct NewExperimentProject {
    pub id: String,
    pub experiment_id: String,
    pub variant_id: Option<String>,
    pub project_id: String,
}

/// 新建评价指标。
#[derive(Debug, Clone)]
pub struct NewExperimentMetric {
    pub id: String,
    pub experiment_id: String,
    pub metric_code: String,
    pub evaluation_method: Option<String>,
}

/// 新建实验结果。
#[derive(Debug, Clone)]
pub struct NewExperimentResult {
    pub id: String,
    pub experiment_id: String,
    pub result_summary: Option<String>,
    pub statistical_result_json: Option<String>,
    pub limitations: Option<String>,
    pub conclusion: Option<String>,
    pub created_at: String,
}

/// 实验主记录更新字段（乐观字段集合；未传字段保持原值）。
#[derive(Debug, Clone, Default)]
pub struct ExperimentUpdate {
    pub experiment_name: Option<String>,
    pub objective: Option<String>,
    pub hypothesis: Option<String>,
    pub status: Option<ExperimentStatus>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
}

// ---------------------------------------------------------------------------
// 仓储端口
// ---------------------------------------------------------------------------

/// 创作实验仓储端口。
#[allow(async_fn_in_trait)]
pub trait ExperimentRepository: Send + Sync {
    /// 插入一条实验主记录并返回落库记录。
    async fn create_experiment(
        &self,
        experiment: &NewExperiment,
    ) -> Result<ExperimentRecord, AppError>;

    /// 按 ID 查询实验；不存在返回 `Ok(None)`。
    async fn find_experiment(&self, id: &str) -> Result<Option<ExperimentRecord>, AppError>;

    /// 列出实验，可按状态过滤，创建时间最新在前。
    async fn list_experiments(
        &self,
        status: Option<&str>,
    ) -> Result<Vec<ExperimentRecord>, AppError>;

    /// 按 ID 更新实验可变字段；返回受影响行数（0 表示不存在）。
    async fn update_experiment(
        &self,
        id: &str,
        update: &ExperimentUpdate,
        updated_at: &str,
    ) -> Result<u32, AppError>;

    /// 插入一个实验组 / 对照组并返回落库记录。
    async fn create_variant(
        &self,
        variant: &NewExperimentVariant,
    ) -> Result<ExperimentVariantRecord, AppError>;

    /// 按实验列出分组。
    async fn list_variants(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentVariantRecord>, AppError>;

    /// 插入一条项目关联；UNIQUE(experiment_id, project_id) 冲突由适配器映射。
    async fn add_project(
        &self,
        project: &NewExperimentProject,
    ) -> Result<ExperimentProjectRecord, AppError>;

    /// 按实验列出参与项目。
    async fn list_projects(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentProjectRecord>, AppError>;

    /// 插入一条评价指标。
    async fn add_metric(
        &self,
        metric: &NewExperimentMetric,
    ) -> Result<ExperimentMetricRecord, AppError>;

    /// 按实验列出评价指标。
    async fn list_metrics(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentMetricRecord>, AppError>;

    /// 插入一条实验结果并返回落库记录。
    async fn create_result(
        &self,
        result: &NewExperimentResult,
    ) -> Result<ExperimentResultRecord, AppError>;

    /// 按实验列出结果，创建时间最新在前。
    async fn list_results(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentResultRecord>, AppError>;
}

/// 创作实验域审计写入端口（追加写一条审计记录，脱敏由适配器负责）。
#[allow(async_fn_in_trait)]
pub trait ExperimentAuditPort {
    /// 追加写一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
