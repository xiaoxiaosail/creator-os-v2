//! 预测域模型、状态枚举与仓储端口（docs/04 §5.8；docs/14 §2–§7）。
//!
//! 本模块只承载领域实体、状态、列表条件与仓储端口；不出现 SQL、运行时或 IPC 类型
//! （docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。
//!
//! 口径要点：
//! - 预测模型必须版本化；正式版本不可变，算法 / 特征 schema / 参数修改必须创建新版本；
//! - 每次预测绑定模型版本、目标版本、预测时间与数据截止时间；特征快照保存后不可修改；
//! - 预测记录只追加不覆盖，新预测不修改旧预测；
//! - 无校准依据时 `confidence_level` / `probability` 为 `None`，不填 0、不伪造；
//! - `relative_error` 在 actual 为 0 或缺失时为 `None`；无区间时 `interval_covered` 为 `None`。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 模型 / 模型版本生命周期状态（docs/14 §6.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PredictionModelStatus {
    /// 草稿（未启用）。
    Draft,
    /// 启用中。
    Enabled,
    /// 已停用。
    Disabled,
    /// 已归档。
    Archived,
}

impl PredictionModelStatus {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[Self::Draft, Self::Enabled, Self::Disabled, Self::Archived];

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

/// 预测算法类型（docs/14 §6.1；P1 不冻结具体算法，仅记录类型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AlgorithmType {
    /// 基线均值（账号 / 平台历史均值）。
    BaselineAverage,
    /// 统计回归。
    StatisticalRegression,
    /// 梯度提升树。
    GradientBoosting,
    /// 其他 / 后续算法。
    Other,
}

impl AlgorithmType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BaselineAverage => "baseline_average",
            Self::StatisticalRegression => "statistical_regression",
            Self::GradientBoosting => "gradient_boosting",
            Self::Other => "other",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "baseline_average" => Some(Self::BaselineAverage),
            "statistical_regression" => Some(Self::StatisticalRegression),
            "gradient_boosting" => Some(Self::GradientBoosting),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

/// 特征分组（docs/14 §3.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FeatureGroup {
    /// 账号特征。
    Account,
    /// 内容特征。
    Content,
    /// 视听特征。
    Audiovisual,
    /// 受众特征。
    Audience,
    /// 环境特征。
    Environment,
    /// 传播特征。
    Spread,
}

impl FeatureGroup {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Content => "content",
            Self::Audiovisual => "audiovisual",
            Self::Audience => "audience",
            Self::Environment => "environment",
            Self::Spread => "spread",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "account" => Some(Self::Account),
            "content" => Some(Self::Content),
            "audiovisual" => Some(Self::Audiovisual),
            "audience" => Some(Self::Audience),
            "environment" => Some(Self::Environment),
            "spread" => Some(Self::Spread),
            _ => None,
        }
    }
}

/// 特征数据类型（docs/14 §3.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FeatureDataType {
    /// 数值型。
    Numeric,
    /// 分类型。
    Categorical,
    /// 布尔型。
    Boolean,
    /// 文本型。
    Text,
}

impl FeatureDataType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Numeric => "numeric",
            Self::Categorical => "categorical",
            Self::Boolean => "boolean",
            Self::Text => "text",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "numeric" => Some(Self::Numeric),
            "categorical" => Some(Self::Categorical),
            "boolean" => Some(Self::Boolean),
            "text" => Some(Self::Text),
            _ => None,
        }
    }
}

/// 预测对象类型（docs/14 §3.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PredictionTargetType {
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

impl PredictionTargetType {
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

/// 预测运行状态（docs/14 §2.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PredictionStatus {
    /// 已创建，尚未执行。
    Pending,
    /// 正在构建特征快照。
    FeaturePreparing,
    /// 预测执行中。
    Running,
    /// 预测完成，结果可用。
    Completed,
    /// 数据不足，按规则输出部分结果或不输出。
    InsufficientData,
    /// 执行失败。
    Failed,
    /// 用户取消。
    Cancelled,
}

impl PredictionStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::FeaturePreparing => "feature_preparing",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::InsufficientData => "insufficient_data",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "feature_preparing" => Some(Self::FeaturePreparing),
            "running" => Some(Self::Running),
            "completed" => Some(Self::Completed),
            "insufficient_data" => Some(Self::InsufficientData),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// 是否已终态（不能重复执行）。
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::InsufficientData | Self::Failed | Self::Cancelled
        )
    }
}

/// 情景类型（docs/14 §4.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ScenarioType {
    /// 基准情景。
    Base,
    /// 乐观情景。
    Optimistic,
    /// 悲观情景。
    Pessimistic,
}

impl ScenarioType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Optimistic => "optimistic",
            Self::Pessimistic => "pessimistic",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "base" => Some(Self::Base),
            "optimistic" => Some(Self::Optimistic),
            "pessimistic" => Some(Self::Pessimistic),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 持久化记录
// ---------------------------------------------------------------------------

/// 预测模型记录（docs/04 §5.8 `prediction_models`）。
#[derive(Debug, Clone, Serialize)]
pub struct PredictionModelRecord {
    pub id: String,
    pub model_code: String,
    pub model_name: String,
    pub platform_id: Option<String>,
    pub model_type: String,
    pub description: Option<String>,
    pub status: PredictionModelStatus,
    pub created_at: String,
}

/// 预测模型版本记录（docs/04 §5.8 `prediction_model_versions`）。
#[derive(Debug, Clone, Serialize)]
pub struct PredictionModelVersionRecord {
    pub id: String,
    pub prediction_model_id: String,
    pub version_number: i32,
    pub algorithm_type: AlgorithmType,
    pub feature_schema_version: String,
    pub model_parameters_json: Option<String>,
    pub training_data_period: Option<String>,
    pub validation_method: Option<String>,
    pub version_status: PredictionModelStatus,
    pub created_at: String,
}

/// 预测特征定义记录（docs/04 §5.8 `prediction_features`）。
#[derive(Debug, Clone, Serialize)]
pub struct PredictionFeatureRecord {
    pub id: String,
    pub feature_code: String,
    pub feature_name: String,
    pub feature_group: FeatureGroup,
    pub data_type: FeatureDataType,
    pub description: Option<String>,
    pub availability_rule: Option<String>,
}

/// 预测运行记录（docs/04 §5.8 `prediction_runs`）。
#[derive(Debug, Clone, Serialize)]
pub struct PredictionRunRecord {
    pub id: String,
    pub project_id: String,
    pub prediction_model_version_id: String,
    pub target_type: PredictionTargetType,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub prediction_time: String,
    pub prediction_horizon: Option<String>,
    pub platform_id: Option<String>,
    pub prediction_status: PredictionStatus,
    pub data_cutoff_at: String,
    pub feature_snapshot_id: Option<String>,
    pub created_at: String,
}

/// 预测结果记录（docs/04 §5.8 `prediction_results`）。
#[derive(Debug, Clone, Serialize)]
pub struct PredictionResultRecord {
    pub id: String,
    pub prediction_run_id: String,
    pub metric_code: String,
    /// 预测值；未预测指标为 `None`（不填 0、不伪造）。
    pub predicted_value: Option<f64>,
    pub lower_bound: Option<f64>,
    pub upper_bound: Option<f64>,
    /// 置信水平；无校准依据时为 `None`。
    pub confidence_level: Option<f64>,
    pub scenario_type: ScenarioType,
    /// 概率；无校准依据时为 `None`。
    pub probability: Option<f64>,
    pub unit: Option<String>,
    pub created_at: String,
}

/// 特征快照记录（docs/04 §5.8 `prediction_feature_snapshots`；快照不可变）。
#[derive(Debug, Clone, Serialize)]
pub struct FeatureSnapshotRecord {
    pub id: String,
    pub prediction_run_id: String,
    pub feature_schema_version: String,
    pub feature_values_json: Option<String>,
    pub source_summary_json: Option<String>,
    pub created_at: String,
}

/// 预测误差记录（docs/04 §5.8 `prediction_errors`）。
#[derive(Debug, Clone, Serialize)]
pub struct PredictionErrorRecord {
    pub id: String,
    pub prediction_run_id: String,
    pub actual_observation_id: Option<String>,
    pub metric_code: String,
    pub absolute_error: Option<f64>,
    /// 相对误差；actual 为 0 或缺失时为 `None`。
    pub relative_error: Option<f64>,
    /// 区间是否覆盖；无区间时为 `None`。
    pub interval_covered: Option<bool>,
    pub calculated_at: String,
}

/// 模型校准记录（docs/04 §5.8 `model_calibrations`）。
#[derive(Debug, Clone, Serialize)]
pub struct ModelCalibrationRecord {
    pub id: String,
    pub prediction_model_version_id: String,
    pub calibration_period_start: Option<String>,
    pub calibration_period_end: Option<String>,
    pub calibration_method: String,
    pub calibration_parameters_json: Option<String>,
    pub validation_result_json: Option<String>,
    pub calibration_status: String,
    pub created_at: String,
}

/// 平台 / 账号基准记录（docs/04 §5.8 `platform_baselines`）。
#[derive(Debug, Clone, Serialize)]
pub struct PlatformBaselineRecord {
    pub id: String,
    pub platform_id: String,
    pub creator_account_id: Option<String>,
    pub content_type: String,
    pub metric_code: String,
    pub baseline_value: Option<f64>,
    pub sample_size: Option<i32>,
    pub observation_period: Option<String>,
    pub calculation_method: Option<String>,
    pub updated_at: String,
}

/// 受众分组记录（docs/04 §5.8 `audience_segments`）。
#[derive(Debug, Clone, Serialize)]
pub struct AudienceSegmentRecord {
    pub id: String,
    pub segment_code: String,
    pub segment_name: String,
    pub description: Option<String>,
    pub segmentation_method: Option<String>,
    pub criteria_json: Option<String>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// 新建命令（仓储端口入参）
// ---------------------------------------------------------------------------

/// 新建预测模型。
#[derive(Debug, Clone)]
pub struct NewPredictionModel {
    pub id: String,
    pub model_code: String,
    pub model_name: String,
    pub platform_id: Option<String>,
    pub model_type: String,
    pub description: Option<String>,
    pub created_at: String,
}

/// 新建预测模型版本。
#[derive(Debug, Clone)]
pub struct NewPredictionModelVersion {
    pub id: String,
    pub prediction_model_id: String,
    pub version_number: i32,
    pub algorithm_type: AlgorithmType,
    pub feature_schema_version: String,
    pub model_parameters_json: Option<String>,
    pub training_data_period: Option<String>,
    pub validation_method: Option<String>,
    pub created_at: String,
}

/// 新建预测特征定义。
#[derive(Debug, Clone)]
pub struct NewPredictionFeature {
    pub id: String,
    pub feature_code: String,
    pub feature_name: String,
    pub feature_group: FeatureGroup,
    pub data_type: FeatureDataType,
    pub description: Option<String>,
    pub availability_rule: Option<String>,
}

/// 新建预测运行。
#[derive(Debug, Clone)]
pub struct NewPredictionRun {
    pub id: String,
    pub project_id: String,
    pub prediction_model_version_id: String,
    pub target_type: PredictionTargetType,
    pub target_id: String,
    pub target_version_id: Option<String>,
    pub prediction_time: String,
    pub prediction_horizon: Option<String>,
    pub platform_id: Option<String>,
    pub prediction_status: PredictionStatus,
    pub data_cutoff_at: String,
    pub feature_snapshot_id: Option<String>,
    pub created_at: String,
}

/// 新建预测结果。
#[derive(Debug, Clone)]
pub struct NewPredictionResult {
    pub id: String,
    pub prediction_run_id: String,
    pub metric_code: String,
    pub predicted_value: Option<f64>,
    pub lower_bound: Option<f64>,
    pub upper_bound: Option<f64>,
    pub confidence_level: Option<f64>,
    pub scenario_type: ScenarioType,
    pub probability: Option<f64>,
    pub unit: Option<String>,
    pub created_at: String,
}

/// 新建特征快照。
#[derive(Debug, Clone)]
pub struct NewFeatureSnapshot {
    pub id: String,
    pub prediction_run_id: String,
    pub feature_schema_version: String,
    pub feature_values_json: Option<String>,
    pub source_summary_json: Option<String>,
    pub created_at: String,
}

/// 新建模型校准记录。
#[derive(Debug, Clone)]
pub struct NewModelCalibration {
    pub id: String,
    pub prediction_model_version_id: String,
    pub calibration_period_start: Option<String>,
    pub calibration_period_end: Option<String>,
    pub calibration_method: String,
    pub calibration_parameters_json: Option<String>,
    pub validation_result_json: Option<String>,
    pub calibration_status: String,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// 仓储端口
// ---------------------------------------------------------------------------

/// 预测模型 / 版本 / 特征定义仓储端口。
#[allow(async_fn_in_trait)]
pub trait PredictionModelRepository: Send + Sync {
    /// 插入一条预测模型并返回落库记录。
    async fn create_model(
        &self,
        model: &NewPredictionModel,
    ) -> Result<PredictionModelRecord, AppError>;

    /// 按 ID 查询模型；不存在返回 `Ok(None)`。
    async fn find_model(&self, id: &str) -> Result<Option<PredictionModelRecord>, AppError>;

    /// 列出全部模型，按编码排序。
    async fn list_models(&self) -> Result<Vec<PredictionModelRecord>, AppError>;

    /// 插入一条模型版本并返回落库记录。
    async fn create_version(
        &self,
        version: &NewPredictionModelVersion,
    ) -> Result<PredictionModelVersionRecord, AppError>;

    /// 按 ID 查询版本；不存在返回 `Ok(None)`。
    async fn find_version(
        &self,
        id: &str,
    ) -> Result<Option<PredictionModelVersionRecord>, AppError>;

    /// 按模型列出版本，版本号升序。
    async fn list_versions(
        &self,
        model_id: &str,
    ) -> Result<Vec<PredictionModelVersionRecord>, AppError>;

    /// 更新版本生命周期状态（启用 / 停用 / 归档；算法与参数不允许变更）。
    /// 返回受影响行数（0 表示版本不存在）。
    async fn update_version_status(
        &self,
        id: &str,
        status: PredictionModelStatus,
    ) -> Result<u32, AppError>;

    /// 按特征编码查询特征定义；不存在返回 `Ok(None)`。
    async fn find_feature(&self, code: &str) -> Result<Option<PredictionFeatureRecord>, AppError>;

    /// 插入一条特征定义并返回落库记录。
    async fn create_feature(
        &self,
        feature: &NewPredictionFeature,
    ) -> Result<PredictionFeatureRecord, AppError>;

    /// 列出全部特征定义，按编码排序。
    async fn list_features(&self) -> Result<Vec<PredictionFeatureRecord>, AppError>;

    /// 插入一条模型校准记录并返回落库记录。
    async fn create_calibration(
        &self,
        calibration: &NewModelCalibration,
    ) -> Result<ModelCalibrationRecord, AppError>;

    /// 按版本列出校准记录，最新在前。
    async fn list_calibrations(
        &self,
        version_id: &str,
    ) -> Result<Vec<ModelCalibrationRecord>, AppError>;
}

/// 预测运行 / 结果 / 快照 / 误差仓储端口。
#[allow(async_fn_in_trait)]
pub trait PredictionRunRepository: Send + Sync {
    /// 插入一条预测运行并返回落库记录。
    async fn create_run(&self, run: &NewPredictionRun) -> Result<PredictionRunRecord, AppError>;

    /// 按 ID 查询预测运行；不存在返回 `Ok(None)`。
    async fn find_run(&self, id: &str) -> Result<Option<PredictionRunRecord>, AppError>;

    /// 按项目（可空对象类型 / 对象 ID 过滤）列出预测运行，最新在前。
    async fn list_runs(
        &self,
        project_id: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
    ) -> Result<Vec<PredictionRunRecord>, AppError>;

    /// 回写运行状态与特征快照 ID。
    async fn update_run_status(
        &self,
        id: &str,
        status: PredictionStatus,
        feature_snapshot_id: Option<&str>,
    ) -> Result<(), AppError>;

    /// 插入一条预测结果并返回落库记录。
    async fn add_result(
        &self,
        result: &NewPredictionResult,
    ) -> Result<PredictionResultRecord, AppError>;

    /// 按运行列出预测结果。
    async fn list_results(&self, run_id: &str) -> Result<Vec<PredictionResultRecord>, AppError>;

    /// 插入一条特征快照并返回落库记录。
    async fn create_snapshot(
        &self,
        snapshot: &NewFeatureSnapshot,
    ) -> Result<FeatureSnapshotRecord, AppError>;

    /// 按 ID 查询特征快照；不存在返回 `Ok(None)`。
    async fn find_snapshot(&self, id: &str) -> Result<Option<FeatureSnapshotRecord>, AppError>;

    /// 按运行列出误差记录，最新在前。
    async fn list_errors(&self, run_id: &str) -> Result<Vec<PredictionErrorRecord>, AppError>;

    /// 按运行 + 指标查询误差记录；不存在返回 `Ok(None)`。
    async fn find_error(
        &self,
        run_id: &str,
        metric_code: &str,
    ) -> Result<Option<PredictionErrorRecord>, AppError>;

    /// 插入或更新一条误差记录（派生数据可重算；原始预测与观测不被覆盖）。
    async fn upsert_error(
        &self,
        error: &PredictionErrorRecord,
    ) -> Result<PredictionErrorRecord, AppError>;
}

/// 预测域审计写入端口（与其他域一致：追加写一条审计记录，快照脱敏由适配器负责）。
#[allow(async_fn_in_trait)]
pub trait PredictionAuditPort {
    /// 追加写一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
