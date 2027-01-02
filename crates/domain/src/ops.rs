//! 发布与运营域模型、状态枚举与仓储端口（docs/04 §5.9、V1.2.3；docs/02 §11；docs/15 §3.2/§8.1）。
//!
//! 本模块只承载领域实体、状态、列表条件与仓储端口；不出现 SQL、运行时或 IPC 类型
//! （docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。
//!
//! 口径要点：
//! - 发布记录是发布事实源；一个项目可跨平台 / 重复发布多条，新记录不覆盖旧记录；
//! - 每次采集生成新快照，历史快照与观测不被新批次覆盖；
//! - 观测保留规范化数值与平台原始值 / 文本，标准化结果不覆盖原始数据；
//! - 缺失值、非数值观测以 NULL / 文本承载，不填 0、不伪造；
//! - 分析报告及其版本只追加，历史版本保留不被覆盖。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 发布记录状态（docs/04 §5.9 `publish_status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PublishStatus {
    /// 草稿（尚未发布）。
    Draft,
    /// 已发布。
    Published,
    /// 已归档 / 下架。
    Archived,
}

impl PublishStatus {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[Self::Draft, Self::Published, Self::Archived];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Archived => "archived",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "published" => Some(Self::Published),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

/// 采集批次状态（docs/04 §5.9 `collection_status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CollectionStatus {
    /// 待采集。
    Pending,
    /// 已采集完成。
    Collected,
    /// 采集失败。
    Failed,
}

impl CollectionStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Collected => "collected",
            Self::Failed => "failed",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "collected" => Some(Self::Collected),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// 观测来源类型（docs/15 §3.1；与其他域来源口径保持一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ObservationSourceType {
    /// 用户手工录入。
    ManualEntry,
    /// 平台导出文件或官方接口采集。
    PlatformImport,
    /// 本地 / NAS 文件导入。
    FileImport,
    /// 外部公开资料或第三方资料。
    ExternalSource,
    /// AI 生成（建议 / 草稿，人工审核后写回）。
    AiGenerated,
    /// 系统按规则计算（派生数据）。
    SystemComputed,
    /// 系统事件产生的事实。
    SystemEvent,
}

impl ObservationSourceType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ManualEntry => "manual_entry",
            Self::PlatformImport => "platform_import",
            Self::FileImport => "file_import",
            Self::ExternalSource => "external_source",
            Self::AiGenerated => "ai_generated",
            Self::SystemComputed => "system_computed",
            Self::SystemEvent => "system_event",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "manual_entry" => Some(Self::ManualEntry),
            "platform_import" => Some(Self::PlatformImport),
            "file_import" => Some(Self::FileImport),
            "external_source" => Some(Self::ExternalSource),
            "ai_generated" => Some(Self::AiGenerated),
            "system_computed" => Some(Self::SystemComputed),
            "system_event" => Some(Self::SystemEvent),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 持久化记录
// ---------------------------------------------------------------------------

/// 发布记录（docs/04 §5.9 `publish_records`）。
#[derive(Debug, Clone, Serialize)]
pub struct PublishRecordRecord {
    pub id: String,
    pub project_id: String,
    pub platform_id: String,
    pub creator_account_id: String,
    pub title: String,
    pub caption: Option<String>,
    pub cover_asset_id: Option<String>,
    pub published_at: Option<String>,
    pub platform_content_id: Option<String>,
    pub content_url: Option<String>,
    pub status: PublishStatus,
    pub created_at: String,
    pub updated_at: String,
}

/// 采集快照（docs/04 §5.9 `publish_snapshots`）。
#[derive(Debug, Clone, Serialize)]
pub struct PublishSnapshotRecord {
    pub id: String,
    pub publish_record_id: String,
    pub collected_at: String,
    pub observation_window: Option<String>,
    pub collection_source: Option<String>,
    pub source_reference: Option<String>,
    pub status: CollectionStatus,
    pub created_at: String,
}

/// 指标字典记录（docs/04 §5.9 `performance_metrics`）。
#[derive(Debug, Clone, Serialize)]
pub struct PerformanceMetricRecord {
    pub id: String,
    pub metric_code: String,
    pub metric_name: String,
    pub metric_category: Option<String>,
    pub unit: Option<String>,
    pub description: Option<String>,
}

/// 表现观测值（docs/04 §5.9 `performance_observations`；V1.2.3）。
#[derive(Debug, Clone, Serialize)]
pub struct PerformanceObservationRecord {
    pub id: String,
    pub publish_snapshot_id: String,
    pub metric_id: String,
    /// 规范化数值；非数值型观测为 `None`，取值见 `metric_value_text`。
    pub metric_value: Option<f64>,
    /// 非数值型 / 平台原始文本值；标准化结果不覆盖该原始值。
    pub metric_value_text: Option<String>,
    pub source_type: ObservationSourceType,
    pub confidence_note: Option<String>,
    pub created_at: String,
}

/// 运营分析报告（docs/04 §5.9 `analytics_reports`）。
#[derive(Debug, Clone, Serialize)]
pub struct AnalyticsReportRecord {
    pub id: String,
    pub report_name: String,
    pub creator_account_id: Option<String>,
    pub platform_id: Option<String>,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub report_type: Option<String>,
    pub report_content: Option<String>,
    pub created_at: String,
}

/// 分析报告版本（docs/04 §5.9 `analytics_report_versions`）。
#[derive(Debug, Clone, Serialize)]
pub struct AnalyticsReportVersionRecord {
    pub id: String,
    pub report_id: String,
    pub version_number: i32,
    pub content: Option<String>,
    pub created_at: String,
}

/// 运营汇总统计（`analytics_summary_get` 返回；均为库内真实计数，不伪造指标）。
#[derive(Debug, Clone, Serialize)]
pub struct OpsSummaryStats {
    /// 发布记录条数。
    pub record_count: i64,
    /// 采集批次数。
    pub snapshot_count: i64,
    /// 观测条数。
    pub observation_count: i64,
    /// 最近一次采集时间；无批次时为 `None`。
    pub latest_collected_at: Option<String>,
}

// ---------------------------------------------------------------------------
// 新建命令（仓储端口入参）
// ---------------------------------------------------------------------------

/// 新建发布记录。
#[derive(Debug, Clone)]
pub struct NewPublishRecord {
    pub id: String,
    pub project_id: String,
    pub platform_id: String,
    pub creator_account_id: String,
    pub title: String,
    pub caption: Option<String>,
    pub cover_asset_id: Option<String>,
    pub published_at: Option<String>,
    pub platform_content_id: Option<String>,
    pub content_url: Option<String>,
    pub status: PublishStatus,
    pub created_at: String,
    pub updated_at: String,
}

/// 新建采集快照。
#[derive(Debug, Clone)]
pub struct NewPublishSnapshot {
    pub id: String,
    pub publish_record_id: String,
    pub collected_at: String,
    pub observation_window: Option<String>,
    pub collection_source: Option<String>,
    pub source_reference: Option<String>,
    pub status: CollectionStatus,
    pub created_at: String,
}

/// 新建指标字典条目。
#[derive(Debug, Clone)]
pub struct NewPerformanceMetric {
    pub id: String,
    pub metric_code: String,
    pub metric_name: String,
    pub metric_category: Option<String>,
    pub unit: Option<String>,
    pub description: Option<String>,
}

/// 新建观测值。
#[derive(Debug, Clone)]
pub struct NewPerformanceObservation {
    pub id: String,
    pub publish_snapshot_id: String,
    pub metric_id: String,
    pub metric_value: Option<f64>,
    pub metric_value_text: Option<String>,
    pub source_type: ObservationSourceType,
    pub confidence_note: Option<String>,
    pub created_at: String,
}

/// 新建分析报告。
#[derive(Debug, Clone)]
pub struct NewAnalyticsReport {
    pub id: String,
    pub report_name: String,
    pub creator_account_id: Option<String>,
    pub platform_id: Option<String>,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub report_type: Option<String>,
    pub report_content: Option<String>,
    pub created_at: String,
}

/// 新建分析报告版本。
#[derive(Debug, Clone)]
pub struct NewAnalyticsReportVersion {
    pub id: String,
    pub report_id: String,
    pub version_number: i32,
    pub content: Option<String>,
    pub created_at: String,
}

/// 发布记录更新字段（乐观字段集合；未传字段保持原值）。
#[derive(Debug, Clone, Default)]
pub struct PublishRecordUpdate {
    pub title: Option<String>,
    pub caption: Option<String>,
    pub cover_asset_id: Option<String>,
    pub published_at: Option<String>,
    pub platform_content_id: Option<String>,
    pub content_url: Option<String>,
    pub status: Option<PublishStatus>,
}

// ---------------------------------------------------------------------------
// 仓储端口
// ---------------------------------------------------------------------------

/// 发布 / 快照 / 指标 / 观测 / 报告仓储端口。
#[allow(async_fn_in_trait)]
pub trait OpsRepository: Send + Sync {
    /// 插入一条发布记录并返回落库记录。
    async fn create_record(
        &self,
        record: &NewPublishRecord,
    ) -> Result<PublishRecordRecord, AppError>;

    /// 按 ID 查询发布记录；不存在返回 `Ok(None)`。
    async fn find_record(&self, id: &str) -> Result<Option<PublishRecordRecord>, AppError>;

    /// 列出发布记录，可按项目过滤，最新在前。
    async fn list_records(
        &self,
        project_id: Option<&str>,
    ) -> Result<Vec<PublishRecordRecord>, AppError>;

    /// 按 ID 更新发布记录可变字段；返回受影响行数（0 表示不存在）。
    async fn update_record(
        &self,
        id: &str,
        update: &PublishRecordUpdate,
        updated_at: &str,
    ) -> Result<u32, AppError>;

    /// 校验账号归属平台：账号存在且其平台与入参平台一致时返回 `true`。
    async fn account_belongs_to_platform(
        &self,
        account_id: &str,
        platform_id: &str,
    ) -> Result<bool, AppError>;

    /// 插入一条采集快照并返回落库记录。
    async fn create_snapshot(
        &self,
        snapshot: &NewPublishSnapshot,
    ) -> Result<PublishSnapshotRecord, AppError>;

    /// 按 ID 查询快照；不存在返回 `Ok(None)`。
    async fn find_snapshot(&self, id: &str) -> Result<Option<PublishSnapshotRecord>, AppError>;

    /// 按发布记录列出快照，采集时间最新在前。
    async fn list_snapshots(
        &self,
        publish_record_id: &str,
    ) -> Result<Vec<PublishSnapshotRecord>, AppError>;

    /// 按指标编码查询指标字典；不存在返回 `Ok(None)`。
    async fn find_metric_by_code(
        &self,
        metric_code: &str,
    ) -> Result<Option<PerformanceMetricRecord>, AppError>;

    /// 插入一条指标字典条目并返回落库记录。
    async fn create_metric(
        &self,
        metric: &NewPerformanceMetric,
    ) -> Result<PerformanceMetricRecord, AppError>;

    /// 列出全部指标字典，按编码排序。
    async fn list_metrics(&self) -> Result<Vec<PerformanceMetricRecord>, AppError>;

    /// 插入一条观测值并返回落库记录。
    async fn create_observation(
        &self,
        observation: &NewPerformanceObservation,
    ) -> Result<PerformanceObservationRecord, AppError>;

    /// 按快照 + 指标查询观测；不存在返回 `Ok(None)`。
    async fn find_observation(
        &self,
        snapshot_id: &str,
        metric_id: &str,
    ) -> Result<Option<PerformanceObservationRecord>, AppError>;

    /// 按快照列出观测值。
    async fn list_observations(
        &self,
        snapshot_id: &str,
    ) -> Result<Vec<PerformanceObservationRecord>, AppError>;

    /// 按快照 + 指标幂等写入：已存在则保留原始观测、不覆盖，返回既有记录。
    async fn upsert_observation(
        &self,
        observation: &NewPerformanceObservation,
    ) -> Result<PerformanceObservationRecord, AppError>;

    /// 插入一条分析报告并返回落库记录。
    async fn create_report(
        &self,
        report: &NewAnalyticsReport,
    ) -> Result<AnalyticsReportRecord, AppError>;

    /// 按 ID 查询报告；不存在返回 `Ok(None)`。
    async fn find_report(&self, id: &str) -> Result<Option<AnalyticsReportRecord>, AppError>;

    /// 列出报告，可按账号过滤，创建时间最新在前。
    async fn list_reports(
        &self,
        creator_account_id: Option<&str>,
    ) -> Result<Vec<AnalyticsReportRecord>, AppError>;

    /// 插入一条报告版本并返回落库记录。
    async fn add_report_version(
        &self,
        version: &NewAnalyticsReportVersion,
    ) -> Result<AnalyticsReportVersionRecord, AppError>;

    /// 按报告列出版本，版本号升序。
    async fn list_report_versions(
        &self,
        report_id: &str,
    ) -> Result<Vec<AnalyticsReportVersionRecord>, AppError>;

    /// 运营汇总计数；可按项目过滤。
    async fn summary(&self, project_id: Option<&str>) -> Result<OpsSummaryStats, AppError>;
}

/// 发布 / 运营域审计写入端口（追加写一条审计记录，脱敏由适配器负责）。
#[allow(async_fn_in_trait)]
pub trait OpsAuditPort {
    /// 追加写一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
