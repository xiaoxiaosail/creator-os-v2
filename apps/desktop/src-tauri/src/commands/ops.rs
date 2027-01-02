//! 发布 / 运营域 IPC 命令（docs/17 §5.4：发布记录、数据批次与观测、运营分析）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、口径与
//! 错误码由服务层返回，错误统一走 [`AppError`] 信封。
//!
//! 本卡只暴露 docs/17 冻结清单内命令；指标字典管理、导入预演 / 提交未在冻结清单中，对应仓储 /
//! 服务能力已落地，命令不在本卡开放，提案在 feedback 申报 W0。

use application::{
    CreateObservationInput, CreatePublishRecordInput, CreateReportInput, CreateSnapshotInput,
    ReportDetail, UpdatePublishRecordInput,
};
use domain::ops::{
    AnalyticsReportRecord, AnalyticsReportVersionRecord, PerformanceObservationRecord,
    PublishRecordRecord, PublishSnapshotRecord,
};
use serde::Deserialize;
use shared::error::AppError;
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_ops_handles;

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 发布记录 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PublishRecordDto {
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
    pub publish_status: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 采集快照 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PublishSnapshotDto {
    pub id: String,
    pub publish_record_id: String,
    pub collected_at: String,
    pub observation_window: Option<String>,
    pub collection_source: Option<String>,
    pub source_reference: Option<String>,
    pub collection_status: String,
    pub created_at: String,
}

/// 观测值 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct PerformanceObservationDto {
    pub id: String,
    pub publish_snapshot_id: String,
    pub metric_id: String,
    pub metric_value: Option<f64>,
    pub metric_value_text: Option<String>,
    pub source_type: String,
    pub confidence_note: Option<String>,
    pub created_at: String,
}

/// 分析报告 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct AnalyticsReportDto {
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

/// 分析报告版本 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct AnalyticsReportVersionDto {
    pub id: String,
    pub report_id: String,
    pub version_number: i32,
    pub content: Option<String>,
    pub created_at: String,
}

/// 报告详情 DTO（报告 + 版本列表）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ReportDetailDto {
    pub report: AnalyticsReportDto,
    pub versions: Vec<AnalyticsReportVersionDto>,
}

/// 运营汇总 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct OpsSummaryDto {
    pub record_count: i32,
    pub snapshot_count: i32,
    pub observation_count: i32,
    pub latest_collected_at: Option<String>,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 发布记录列表查询（可按项目过滤）。
#[derive(Debug, Deserialize, Type)]
pub struct ListPublishRecordsQuery {
    pub project_id: Option<String>,
}

/// 按 ID 读取命令入参。
#[derive(Debug, Deserialize, Type)]
pub struct GetPublishRecordPayload {
    pub record_id: String,
}

/// 创建发布记录入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreatePublishRecordPayload {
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

/// 更新发布记录入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdatePublishRecordPayload {
    pub record_id: String,
    pub title: Option<String>,
    pub caption: Option<String>,
    pub cover_asset_id: Option<String>,
    pub published_at: Option<String>,
    pub platform_content_id: Option<String>,
    pub content_url: Option<String>,
    pub status: Option<String>,
}

/// 创建采集快照入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateSnapshotPayload {
    pub publish_record_id: String,
    pub collected_at: String,
    pub observation_window: Option<String>,
    pub collection_source: Option<String>,
    pub source_reference: Option<String>,
    pub status: Option<String>,
}

/// 观测列表查询（按快照）。
#[derive(Debug, Deserialize, Type)]
pub struct ListObservationsQuery {
    pub snapshot_id: String,
}

/// 创建观测入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateObservationPayload {
    pub snapshot_id: String,
    pub metric_code: String,
    pub metric_value: Option<f64>,
    pub metric_value_text: Option<String>,
    pub source_type: String,
    pub confidence_note: Option<String>,
}

/// 运营汇总查询（可按项目过滤）。
#[derive(Debug, Deserialize, Type)]
pub struct OpsSummaryQuery {
    pub project_id: Option<String>,
}

/// 报告列表查询（可按账号过滤）。
#[derive(Debug, Deserialize, Type)]
pub struct ListReportsQuery {
    pub creator_account_id: Option<String>,
}

/// 按 ID 读取报告入参。
#[derive(Debug, Deserialize, Type)]
pub struct GetReportPayload {
    pub report_id: String,
}

/// 创建分析报告入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateReportPayload {
    pub report_name: String,
    pub creator_account_id: Option<String>,
    pub platform_id: Option<String>,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub report_type: Option<String>,
    pub report_content: Option<String>,
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

/// 列出发布记录，可按项目过滤，最新在前。
#[tauri::command]
pub async fn publish_record_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListPublishRecordsQuery,
) -> Result<Vec<PublishRecordDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let records = handles
        .service
        .list_records(query.project_id.as_deref(), &trace)
        .await?;
    Ok(records.into_iter().map(record_dto).collect())
}

/// 按 ID 读取发布记录。
#[tauri::command]
pub async fn publish_record_get(
    state: tauri::State<'_, crate::state::AppState>,
    payload: GetPublishRecordPayload,
) -> Result<PublishRecordDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let record = handles
        .service
        .get_record(&payload.record_id, &trace)
        .await?;
    Ok(record_dto(record))
}

/// 创建发布记录（校验账号归属平台；状态缺省 `draft`；新记录不覆盖旧记录）。
#[tauri::command]
pub async fn publish_record_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreatePublishRecordPayload,
) -> Result<PublishRecordDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let record = handles
        .service
        .create_record(
            CreatePublishRecordInput {
                project_id: payload.project_id,
                platform_id: payload.platform_id,
                creator_account_id: payload.creator_account_id,
                title: payload.title,
                caption: payload.caption,
                cover_asset_id: payload.cover_asset_id,
                published_at: payload.published_at,
                platform_content_id: payload.platform_content_id,
                content_url: payload.content_url,
                status: payload.status,
            },
            &trace,
        )
        .await?;
    Ok(record_dto(record))
}

/// 更新发布记录可变字段（未传字段保持原值）。
#[tauri::command]
pub async fn publish_record_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdatePublishRecordPayload,
) -> Result<PublishRecordDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let record = handles
        .service
        .update_record(
            &payload.record_id,
            UpdatePublishRecordInput {
                title: payload.title,
                caption: payload.caption,
                cover_asset_id: payload.cover_asset_id,
                published_at: payload.published_at,
                platform_content_id: payload.platform_content_id,
                content_url: payload.content_url,
                status: payload.status,
            },
            &trace,
        )
        .await?;
    Ok(record_dto(record))
}

/// 创建采集快照（只追加，历史快照不被新批次覆盖）。
#[tauri::command]
pub async fn publish_snapshot_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateSnapshotPayload,
) -> Result<PublishSnapshotDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let snapshot = handles
        .service
        .create_snapshot(
            CreateSnapshotInput {
                publish_record_id: payload.publish_record_id,
                collected_at: payload.collected_at,
                observation_window: payload.observation_window,
                collection_source: payload.collection_source,
                source_reference: payload.source_reference,
                status: payload.status,
            },
            &trace,
        )
        .await?;
    Ok(snapshot_dto(snapshot))
}

/// 按快照列出观测值。
#[tauri::command]
pub async fn performance_observation_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListObservationsQuery,
) -> Result<Vec<PerformanceObservationDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let observations = handles
        .service
        .list_observations(&query.snapshot_id, &trace)
        .await?;
    Ok(observations.into_iter().map(observation_dto).collect())
}

/// 创建观测（指标须已在字典中定义；缺失值以 NULL / 文本承载，不填 0、不伪造）。
#[tauri::command]
pub async fn performance_observation_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateObservationPayload,
) -> Result<PerformanceObservationDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let observation = handles
        .service
        .create_observation(
            CreateObservationInput {
                snapshot_id: payload.snapshot_id,
                metric_code: payload.metric_code,
                metric_value: payload.metric_value,
                metric_value_text: payload.metric_value_text,
                source_type: payload.source_type,
                confidence_note: payload.confidence_note,
            },
            &trace,
        )
        .await?;
    Ok(observation_dto(observation))
}

/// 运营汇总计数（库内真实计数，不伪造指标）。
#[tauri::command]
pub async fn analytics_summary_get(
    state: tauri::State<'_, crate::state::AppState>,
    query: OpsSummaryQuery,
) -> Result<OpsSummaryDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let summary = handles
        .service
        .get_summary(query.project_id.as_deref(), &trace)
        .await?;
    Ok(OpsSummaryDto {
        record_count: clamp_count(summary.record_count),
        snapshot_count: clamp_count(summary.snapshot_count),
        observation_count: clamp_count(summary.observation_count),
        latest_collected_at: summary.latest_collected_at,
    })
}

/// 列出分析报告，可按账号过滤，最新在前。
#[tauri::command]
pub async fn analytics_report_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListReportsQuery,
) -> Result<Vec<AnalyticsReportDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let reports = handles
        .service
        .list_reports(query.creator_account_id.as_deref(), &trace)
        .await?;
    Ok(reports.into_iter().map(report_dto).collect())
}

/// 读取报告详情（报告 + 版本列表）。
#[tauri::command]
pub async fn analytics_report_get(
    state: tauri::State<'_, crate::state::AppState>,
    payload: GetReportPayload,
) -> Result<ReportDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let detail = handles
        .service
        .get_report(&payload.report_id, &trace)
        .await?;
    Ok(report_detail_dto(detail))
}

/// 创建分析报告并落首个版本（version_number = 1）。
#[tauri::command]
pub async fn analytics_report_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateReportPayload,
) -> Result<ReportDetailDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ops_handles(&state, &trace)?;
    let detail = handles
        .service
        .create_report(
            CreateReportInput {
                report_name: payload.report_name,
                creator_account_id: payload.creator_account_id,
                platform_id: payload.platform_id,
                period_start: payload.period_start,
                period_end: payload.period_end,
                report_type: payload.report_type,
                report_content: payload.report_content,
            },
            &trace,
        )
        .await?;
    Ok(report_detail_dto(detail))
}

// ---------------------------------------------------------------------------
// 内部 DTO 辅助
// ---------------------------------------------------------------------------

fn record_dto(record: PublishRecordRecord) -> PublishRecordDto {
    PublishRecordDto {
        id: record.id,
        project_id: record.project_id,
        platform_id: record.platform_id,
        creator_account_id: record.creator_account_id,
        title: record.title,
        caption: record.caption,
        cover_asset_id: record.cover_asset_id,
        published_at: record.published_at,
        platform_content_id: record.platform_content_id,
        content_url: record.content_url,
        publish_status: record.status.as_str().to_owned(),
        created_at: record.created_at,
        updated_at: record.updated_at,
    }
}

fn snapshot_dto(snapshot: PublishSnapshotRecord) -> PublishSnapshotDto {
    PublishSnapshotDto {
        id: snapshot.id,
        publish_record_id: snapshot.publish_record_id,
        collected_at: snapshot.collected_at,
        observation_window: snapshot.observation_window,
        collection_source: snapshot.collection_source,
        source_reference: snapshot.source_reference,
        collection_status: snapshot.status.as_str().to_owned(),
        created_at: snapshot.created_at,
    }
}

fn observation_dto(observation: PerformanceObservationRecord) -> PerformanceObservationDto {
    PerformanceObservationDto {
        id: observation.id,
        publish_snapshot_id: observation.publish_snapshot_id,
        metric_id: observation.metric_id,
        metric_value: observation.metric_value,
        metric_value_text: observation.metric_value_text,
        source_type: observation.source_type.as_str().to_owned(),
        confidence_note: observation.confidence_note,
        created_at: observation.created_at,
    }
}

fn report_dto(report: AnalyticsReportRecord) -> AnalyticsReportDto {
    AnalyticsReportDto {
        id: report.id,
        report_name: report.report_name,
        creator_account_id: report.creator_account_id,
        platform_id: report.platform_id,
        period_start: report.period_start,
        period_end: report.period_end,
        report_type: report.report_type,
        report_content: report.report_content,
        created_at: report.created_at,
    }
}

fn report_version_dto(version: AnalyticsReportVersionRecord) -> AnalyticsReportVersionDto {
    AnalyticsReportVersionDto {
        id: version.id,
        report_id: version.report_id,
        version_number: version.version_number,
        content: version.content,
        created_at: version.created_at,
    }
}

fn report_detail_dto(detail: ReportDetail) -> ReportDetailDto {
    ReportDetailDto {
        report: report_dto(detail.report),
        versions: detail
            .versions
            .into_iter()
            .map(report_version_dto)
            .collect(),
    }
}

/// 库内计数为 i64，导出给前端的 DTO 采用 i32（specta 禁止 i64/usize 导出，避免 BigInt 精度丢失），超上限饱和。
fn clamp_count(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
