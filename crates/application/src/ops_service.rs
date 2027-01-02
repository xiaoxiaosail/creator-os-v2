//! 发布 / 运营域用例服务（发布记录、采集快照、指标、观测、分析报告与版本）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加（docs/06 §5.3）。
//! 本层不写 SQL、不接触运行时；错误口径：校验失败 `VALIDATION_FAILED`；记录不存在
//! `NOT_FOUND`；唯一 / 外键冲突 `CONFLICT` / `PRECONDITION_FAILED`（均为 shared 冻结错误码，
//! 不新增码）。
//!
//! 领域规则（docs/04 §5.9、V1.2.3；docs/15 §3.2/§8.1）：
//! - 发布记录是事实源；跨平台 / 重复发布新增记录，不覆盖旧记录；
//! - 采集批次与观测只追加，新批次不覆盖历史快照与观测；
//! - 观测保留规范化数值与平台原始文本；标准化结果不覆盖原始值；
//! - 缺失值 / 非数值观测以 NULL / 文本承载，不填 0、不伪造；
//! - 指标编码映射需先在指标字典中定义，不由系统猜测同名口径。

use domain::ops::{
    AnalyticsReportRecord, AnalyticsReportVersionRecord, CollectionStatus, NewAnalyticsReport,
    NewAnalyticsReportVersion, NewPerformanceObservation, NewPublishRecord, NewPublishSnapshot,
    ObservationSourceType, OpsAuditPort, OpsRepository, OpsSummaryStats,
    PerformanceObservationRecord, PublishRecordRecord, PublishRecordUpdate, PublishSnapshotRecord,
    PublishStatus,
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

/// 创建发布记录入参。
#[derive(Debug, Clone)]
pub struct CreatePublishRecordInput {
    pub project_id: String,
    pub platform_id: String,
    pub creator_account_id: String,
    pub title: String,
    pub caption: Option<String>,
    pub cover_asset_id: Option<String>,
    pub published_at: Option<String>,
    pub platform_content_id: Option<String>,
    pub content_url: Option<String>,
    pub status: Option<String>,
}

/// 更新发布记录入参（未传字段保持原值）。
#[derive(Debug, Clone, Default)]
pub struct UpdatePublishRecordInput {
    pub title: Option<String>,
    pub caption: Option<String>,
    pub cover_asset_id: Option<String>,
    pub published_at: Option<String>,
    pub platform_content_id: Option<String>,
    pub content_url: Option<String>,
    pub status: Option<String>,
}

/// 创建采集快照入参。
#[derive(Debug, Clone)]
pub struct CreateSnapshotInput {
    pub publish_record_id: String,
    pub collected_at: String,
    pub observation_window: Option<String>,
    pub collection_source: Option<String>,
    pub source_reference: Option<String>,
    pub status: Option<String>,
}

/// 创建单条观测入参。
#[derive(Debug, Clone)]
pub struct CreateObservationInput {
    pub snapshot_id: String,
    pub metric_code: String,
    pub metric_value: Option<f64>,
    pub metric_value_text: Option<String>,
    pub source_type: String,
    pub confidence_note: Option<String>,
}

/// 导入预演的单行观测（表格 / CSV 行；原始值保留在文本字段）。
#[derive(Debug, Clone)]
pub struct PreviewObservationRow {
    pub metric_code: String,
    pub metric_value: Option<f64>,
    pub metric_value_text: Option<String>,
    pub source_type: String,
    pub confidence_note: Option<String>,
}

/// 预演单行错误。
#[derive(Debug, Clone)]
pub struct PreviewRowError {
    pub index: i32,
    pub field: String,
    pub message: String,
}

/// 导入预演报告：通过行（已解析指标）与错误行；不落库。
#[derive(Debug, Clone)]
pub struct ObservationPreview {
    pub valid_rows: Vec<ResolvedObservationRow>,
    pub errors: Vec<PreviewRowError>,
}

/// 预演通过、待提交的单行观测（指标已解析为字典 ID）。
#[derive(Debug, Clone)]
pub struct ResolvedObservationRow {
    pub metric_id: String,
    pub metric_value: Option<f64>,
    pub metric_value_text: Option<String>,
    pub source_type: ObservationSourceType,
    pub confidence_note: Option<String>,
}

/// 创建分析报告入参。
#[derive(Debug, Clone)]
pub struct CreateReportInput {
    pub report_name: String,
    pub creator_account_id: Option<String>,
    pub platform_id: Option<String>,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub report_type: Option<String>,
    pub report_content: Option<String>,
}

/// 报告详情（报告 + 版本列表）。
#[derive(Debug, Clone)]
pub struct ReportDetail {
    pub report: AnalyticsReportRecord,
    pub versions: Vec<AnalyticsReportVersionRecord>,
}

// ---------------------------------------------------------------------------
// 服务
// ---------------------------------------------------------------------------

/// 发布 / 运营域用例服务。
pub struct OpsService<R, A>
where
    R: OpsRepository,
    A: OpsAuditPort,
{
    repo: R,
    audit: A,
}

impl<R, A> OpsService<R, A>
where
    R: OpsRepository,
    A: OpsAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(repo: R, audit: A) -> Self {
        Self { repo, audit }
    }

    /// 列出发布记录，可按项目过滤。
    pub async fn list_records(
        &self,
        project_id: Option<&str>,
        trace: &TraceId,
    ) -> Result<Vec<PublishRecordRecord>, AppError> {
        let _ = trace;
        self.repo.list_records(project_id).await
    }

    /// 按 ID 读取发布记录。
    pub async fn get_record(
        &self,
        id: &str,
        trace: &TraceId,
    ) -> Result<PublishRecordRecord, AppError> {
        self.repo
            .find_record(id)
            .await?
            .ok_or_else(|| not_found("发布记录不存在", trace))
    }

    /// 创建发布记录（校验账号归属平台；状态缺省 `draft`）。
    pub async fn create_record(
        &self,
        input: CreatePublishRecordInput,
        trace: &TraceId,
    ) -> Result<PublishRecordRecord, AppError> {
        let project_id = require_text("project_id", &input.project_id, TEXT_MAX, trace)?;
        let platform_id = require_text("platform_id", &input.platform_id, TEXT_MAX, trace)?;
        let creator_account_id = require_text(
            "creator_account_id",
            &input.creator_account_id,
            TEXT_MAX,
            trace,
        )?;
        let title = require_text("title", &input.title, TEXT_MAX, trace)?;

        let belongs = self
            .repo
            .account_belongs_to_platform(&creator_account_id, &platform_id)
            .await?;
        if !belongs {
            return Err(validation_failed(
                "creator_account_id",
                "账号不属于所选平台",
                trace,
            ));
        }

        let caption = optional_text(input.caption, trace)?;
        let cover_asset_id = optional_text(input.cover_asset_id, trace)?;
        let published_at = optional_text(input.published_at, trace)?;
        let platform_content_id = optional_text(input.platform_content_id, trace)?;
        let content_url = optional_text(input.content_url, trace)?;
        let status = match input.status {
            Some(raw) => parse_publish_status(&raw, trace)?,
            None => PublishStatus::Draft,
        };

        let now = current_timestamp_iso();
        let new_record = NewPublishRecord {
            id: new_uuid(),
            project_id,
            platform_id,
            creator_account_id,
            title,
            caption,
            cover_asset_id,
            published_at,
            platform_content_id,
            content_url,
            status,
            created_at: now.clone(),
            updated_at: now,
        };
        let record = self.repo.create_record(&new_record).await?;

        self.record_audit(
            "publish_record",
            "publish.record.create",
            &record.id,
            Some(json!({
                "project_id": record.project_id,
                "platform_id": record.platform_id,
                "status": record.status.as_str(),
            })),
            trace,
        )
        .await?;

        Ok(record)
    }

    /// 更新发布记录可变字段（不覆盖审计与不可变关联）。
    pub async fn update_record(
        &self,
        id: &str,
        input: UpdatePublishRecordInput,
        trace: &TraceId,
    ) -> Result<PublishRecordRecord, AppError> {
        let existing = self
            .repo
            .find_record(id)
            .await?
            .ok_or_else(|| not_found("发布记录不存在", trace))?;

        let status = match input.status {
            Some(raw) => Some(parse_publish_status(&raw, trace)?),
            None => None,
        };
        let update = PublishRecordUpdate {
            title: optional_text(input.title, trace)?,
            caption: optional_text(input.caption, trace)?,
            cover_asset_id: optional_text(input.cover_asset_id, trace)?,
            published_at: optional_text(input.published_at, trace)?,
            platform_content_id: optional_text(input.platform_content_id, trace)?,
            content_url: optional_text(input.content_url, trace)?,
            status,
        };

        let updated_at = current_timestamp_iso();
        let affected = self.repo.update_record(id, &update, &updated_at).await?;
        if affected == 0 {
            return Err(not_found("发布记录不存在", trace));
        }

        self.record_audit(
            "publish_record",
            "publish.record.update",
            &existing.id,
            Some(json!({ "updated_at": updated_at })),
            trace,
        )
        .await?;

        self.repo
            .find_record(id)
            .await?
            .ok_or_else(|| not_found("发布记录不存在", trace))
    }

    /// 创建采集快照（记录采集时间、窗口、来源与引用；只追加不覆盖）。
    pub async fn create_snapshot(
        &self,
        input: CreateSnapshotInput,
        trace: &TraceId,
    ) -> Result<PublishSnapshotRecord, AppError> {
        let publish_record_id = require_text(
            "publish_record_id",
            &input.publish_record_id,
            TEXT_MAX,
            trace,
        )?;
        let collected_at = require_text("collected_at", &input.collected_at, TEXT_MAX, trace)?;
        let record = self
            .repo
            .find_record(&publish_record_id)
            .await?
            .ok_or_else(|| not_found("发布记录不存在", trace))?;

        let observation_window = optional_text(input.observation_window, trace)?;
        let collection_source = optional_text(input.collection_source, trace)?;
        let source_reference = optional_text(input.source_reference, trace)?;
        let status = match input.status {
            Some(raw) => parse_collection_status(&raw, trace)?,
            None => CollectionStatus::Collected,
        };

        let now = current_timestamp_iso();
        let new_snapshot = NewPublishSnapshot {
            id: new_uuid(),
            publish_record_id: record.id,
            collected_at,
            observation_window,
            collection_source,
            source_reference,
            status,
            created_at: now,
        };
        let snapshot = self.repo.create_snapshot(&new_snapshot).await?;

        self.record_audit(
            "publish_snapshot",
            "publish.snapshot.create",
            &snapshot.id,
            Some(json!({ "publish_record_id": snapshot.publish_record_id })),
            trace,
        )
        .await?;

        Ok(snapshot)
    }

    /// 按快照列出观测值。
    pub async fn list_observations(
        &self,
        snapshot_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<PerformanceObservationRecord>, AppError> {
        let _ = trace;
        self.repo.list_observations(snapshot_id).await
    }

    /// 创建单条观测（指标须已在字典中定义；原始文本随观测保留）。
    pub async fn create_observation(
        &self,
        input: CreateObservationInput,
        trace: &TraceId,
    ) -> Result<PerformanceObservationRecord, AppError> {
        let snapshot_id = require_text("snapshot_id", &input.snapshot_id, TEXT_MAX, trace)?;
        let metric_code = require_text("metric_code", &input.metric_code, TEXT_MAX, trace)?;
        let source_type = parse_source_type(&input.source_type, trace)?;

        let snapshot = self
            .repo
            .find_snapshot(&snapshot_id)
            .await?
            .ok_or_else(|| not_found("采集快照不存在", trace))?;
        let metric = self
            .repo
            .find_metric_by_code(&metric_code)
            .await?
            .ok_or_else(|| validation_failed("metric_code", "指标未在字典中定义", trace))?;

        let metric_value_text = optional_text(input.metric_value_text, trace)?;
        let confidence_note = optional_text(input.confidence_note, trace)?;
        validate_observation_value(input.metric_value, metric_value_text.as_deref(), trace)?;

        let now = current_timestamp_iso();
        let snapshot_id = snapshot.id.clone();
        let new_observation = NewPerformanceObservation {
            id: new_uuid(),
            publish_snapshot_id: snapshot.id,
            metric_id: metric.id,
            metric_value: input.metric_value,
            metric_value_text,
            source_type,
            confidence_note,
            created_at: now,
        };
        let observation = self.repo.upsert_observation(&new_observation).await?;

        self.record_audit(
            "performance_observation",
            "publish.observation.create",
            &observation.id,
            Some(json!({ "snapshot_id": snapshot_id, "metric_code": metric_code })),
            trace,
        )
        .await?;

        Ok(observation)
    }

    /// 导入预演（dry-run）：逐行校验并解析指标，不落库、不写审计。
    pub async fn preview_observations(
        &self,
        rows: Vec<PreviewObservationRow>,
        trace: &TraceId,
    ) -> Result<ObservationPreview, AppError> {
        let mut valid_rows = Vec::with_capacity(rows.len());
        let mut errors = Vec::new();

        for (index, row) in rows.into_iter().enumerate() {
            let row_index = i32::try_from(index).unwrap_or(-1);
            match self.resolve_preview_row(&row, trace).await {
                Ok(resolved) => valid_rows.push(resolved),
                Err(error) => errors.push(PreviewRowError {
                    index: row_index,
                    field: error_field(&error),
                    message: error.message,
                }),
            }
        }

        Ok(ObservationPreview { valid_rows, errors })
    }

    async fn resolve_preview_row(
        &self,
        row: &PreviewObservationRow,
        trace: &TraceId,
    ) -> Result<ResolvedObservationRow, AppError> {
        let metric_code = require_text("metric_code", &row.metric_code, TEXT_MAX, trace)?;
        let source_type = parse_source_type(&row.source_type, trace)?;
        let metric_value_text = optional_text(row.metric_value_text.clone(), trace)?;
        let confidence_note = optional_text(row.confidence_note.clone(), trace)?;
        validate_observation_value(row.metric_value, metric_value_text.as_deref(), trace)?;

        let metric = self
            .repo
            .find_metric_by_code(&metric_code)
            .await?
            .ok_or_else(|| validation_failed("metric_code", "指标未在字典中定义", trace))?;

        Ok(ResolvedObservationRow {
            metric_id: metric.id,
            metric_value: row.metric_value,
            metric_value_text,
            source_type,
            confidence_note,
        })
    }

    /// 幂等提交预演通过的观测：同一快照 + 指标已存在时保留原始观测、不覆盖。
    pub async fn commit_observations(
        &self,
        snapshot_id: &str,
        rows: Vec<ResolvedObservationRow>,
        trace: &TraceId,
    ) -> Result<Vec<PerformanceObservationRecord>, AppError> {
        let snapshot = self
            .repo
            .find_snapshot(snapshot_id)
            .await?
            .ok_or_else(|| not_found("采集快照不存在", trace))?;

        let now = current_timestamp_iso();
        let mut committed = Vec::with_capacity(rows.len());
        for row in rows {
            let new_observation = NewPerformanceObservation {
                id: new_uuid(),
                publish_snapshot_id: snapshot.id.clone(),
                metric_id: row.metric_id,
                metric_value: row.metric_value,
                metric_value_text: row.metric_value_text,
                source_type: row.source_type,
                confidence_note: row.confidence_note,
                created_at: now.clone(),
            };
            let observation = self.repo.upsert_observation(&new_observation).await?;
            committed.push(observation);
        }

        self.record_audit(
            "performance_observation",
            "publish.observation.commit",
            &snapshot.id,
            Some(json!({ "committed": committed.len() })),
            trace,
        )
        .await?;

        Ok(committed)
    }

    /// 运营汇总计数。
    pub async fn get_summary(
        &self,
        project_id: Option<&str>,
        trace: &TraceId,
    ) -> Result<OpsSummaryStats, AppError> {
        let _ = trace;
        self.repo.summary(project_id).await
    }

    /// 列出分析报告，可按账号过滤。
    pub async fn list_reports(
        &self,
        creator_account_id: Option<&str>,
        trace: &TraceId,
    ) -> Result<Vec<AnalyticsReportRecord>, AppError> {
        let _ = trace;
        self.repo.list_reports(creator_account_id).await
    }

    /// 读取报告详情（报告 + 版本列表）。
    pub async fn get_report(&self, id: &str, trace: &TraceId) -> Result<ReportDetail, AppError> {
        let report = self
            .repo
            .find_report(id)
            .await?
            .ok_or_else(|| not_found("分析报告不存在", trace))?;
        let versions = self.repo.list_report_versions(&report.id).await?;
        Ok(ReportDetail { report, versions })
    }

    /// 创建分析报告并落首个版本（version_number = 1）。
    pub async fn create_report(
        &self,
        input: CreateReportInput,
        trace: &TraceId,
    ) -> Result<ReportDetail, AppError> {
        let report_name = require_text("report_name", &input.report_name, TEXT_MAX, trace)?;
        let creator_account_id = optional_text(input.creator_account_id, trace)?;
        let platform_id = optional_text(input.platform_id, trace)?;
        let period_start = optional_text(input.period_start, trace)?;
        let period_end = optional_text(input.period_end, trace)?;
        let report_type = optional_text(input.report_type, trace)?;
        let report_content = optional_text(input.report_content, trace)?;

        let now = current_timestamp_iso();
        let new_report = NewAnalyticsReport {
            id: new_uuid(),
            report_name,
            creator_account_id,
            platform_id,
            period_start,
            period_end,
            report_type,
            report_content: report_content.clone(),
            created_at: now.clone(),
        };
        let report = self.repo.create_report(&new_report).await?;

        let new_version = NewAnalyticsReportVersion {
            id: new_uuid(),
            report_id: report.id.clone(),
            version_number: 1,
            content: report_content,
            created_at: now,
        };
        let version = self.repo.add_report_version(&new_version).await?;
        let versions = vec![version];

        self.record_audit(
            "analytics_report",
            "analytics.report.create",
            &report.id,
            Some(json!({ "report_name": report.report_name })),
            trace,
        )
        .await?;

        Ok(ReportDetail { report, versions })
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

fn validate_observation_value(
    numeric: Option<f64>,
    text: Option<&str>,
    trace: &TraceId,
) -> Result<(), AppError> {
    match (numeric, text) {
        (None, None) => Err(validation_failed(
            "metric_value",
            "观测数值与原始文本不能同时为空",
            trace,
        )),
        (Some(value), _) if value.is_nan() || value.is_infinite() => {
            Err(validation_failed("metric_value", "观测数值不合法", trace))
        }
        _ => Ok(()),
    }
}

fn parse_publish_status(value: &str, trace: &TraceId) -> Result<PublishStatus, AppError> {
    PublishStatus::from_code(value.trim())
        .ok_or_else(|| validation_failed("status", "发布状态不合法", trace))
}

fn parse_collection_status(value: &str, trace: &TraceId) -> Result<CollectionStatus, AppError> {
    CollectionStatus::from_code(value.trim())
        .ok_or_else(|| validation_failed("status", "采集状态不合法", trace))
}

fn parse_source_type(value: &str, trace: &TraceId) -> Result<ObservationSourceType, AppError> {
    ObservationSourceType::from_code(value.trim())
        .ok_or_else(|| validation_failed("source_type", "来源类型不合法", trace))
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

fn error_field(error: &AppError) -> String {
    error
        .details
        .as_ref()
        .and_then(|details| details.get("field"))
        .and_then(|field| field.as_str())
        .unwrap_or("metric_code")
        .to_owned()
}
