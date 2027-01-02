//! 研究域 IPC 命令（docs/17 §5.2/§5.3：研究任务 / 资料 / 证据 / 报告 / 选题关联）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则与
//! 错误码由服务层返回，错误统一走 [`AppError`] 信封。主张与主张-证据关联的仓储 / 服务
//! 已落地，本卡不暴露未在冻结清单中的命令。

use application::{
    CreateClaimEvidenceLinkInput, CreateResearchClaimInput, CreateResearchEvidenceInput,
    CreateResearchReportInput, CreateResearchSourceInput, CreateResearchTaskInput,
    RestoreReportVersionInput, ReviewResearchReportInput, TopicResearchLinkInput,
    UnlinkClaimEvidenceInput, UpdateResearchSourceInput, UpdateResearchTaskInput,
};
use domain::research::{
    EvidenceGrade, ResearchEvidenceListQuery, ResearchReportListQuery, ResearchSourceListQuery,
    ResearchTaskListQuery,
};
use serde::Deserialize;
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult, SortOrder, ValidatedPage};
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_research_handles;

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 研究任务 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ResearchTaskDto {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub research_question: Option<String>,
    pub objective: Option<String>,
    pub scope: Option<String>,
    pub task_status: String,
    pub revision: i32,
    pub created_at: String,
    pub updated_at: String,
}

/// 研究资料 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ResearchSourceDto {
    pub id: String,
    pub research_task_id: String,
    pub source_type: Option<String>,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub publication_date: Option<String>,
    pub source_url: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub document_asset_id: Option<String>,
    pub source_status: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 研究证据 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ResearchEvidenceDto {
    pub id: String,
    pub research_source_id: String,
    pub evidence_grade: String,
    pub methodology: Option<String>,
    pub sample_description: Option<String>,
    pub applicable_scope: Option<String>,
    pub limitations: Option<String>,
    pub verification_status: String,
    pub created_at: String,
}

/// 研究报告 DTO（详情携带当前版本号与正文；列表摘要不带正文）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ResearchReportDto {
    pub id: String,
    pub research_task_id: String,
    pub title: String,
    pub current_version_id: Option<String>,
    pub report_status: String,
    pub revision: i32,
    pub version_number: Option<i32>,
    pub content: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 选题 ↔ 研究关联 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct TopicResearchLinkDto {
    pub id: String,
    pub topic_id: String,
    pub research_task_id: Option<String>,
    pub research_report_id: Option<String>,
    pub relation_type: String,
    pub created_at: String,
}

/// 研究主张 DTO（W0 裁决 W0-2027-01-02-04 §三）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ResearchClaimDto {
    pub id: String,
    pub research_task_id: String,
    pub claim_text: String,
    pub confidence_level: Option<String>,
    pub verification_status: String,
    pub limitations: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 主张-证据关联 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ClaimEvidenceLinkDto {
    pub id: String,
    pub claim_id: String,
    pub evidence_id: String,
    pub support_type: String,
    pub relevance_note: Option<String>,
}

/// 研究报告历史版本 DTO（只读；恢复只生成新版本，不覆盖历史版本）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ResearchReportVersionDto {
    pub id: String,
    pub report_id: String,
    pub version_number: i32,
    pub content: String,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建研究任务入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateResearchTaskPayload {
    pub project_id: String,
    pub title: String,
    pub research_question: Option<String>,
    pub objective: Option<String>,
    pub scope: Option<String>,
}

/// 编辑研究任务入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateResearchTaskPayload {
    pub id: String,
    pub expected_revision: i32,
    pub title: Option<String>,
    pub research_question: Option<String>,
    pub objective: Option<String>,
    pub scope: Option<String>,
}

/// 创建研究资料入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateResearchSourcePayload {
    pub research_task_id: String,
    pub source_type: Option<String>,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub publication_date: Option<String>,
    pub source_url: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub document_asset_id: Option<String>,
    pub source_status: Option<String>,
}

/// 编辑研究资料入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateResearchSourcePayload {
    pub id: String,
    pub source_type: Option<String>,
    pub title: Option<String>,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub publication_date: Option<String>,
    pub source_url: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub document_asset_id: Option<String>,
    pub source_status: Option<String>,
}

/// 创建研究证据入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateResearchEvidencePayload {
    pub research_source_id: String,
    pub evidence_grade: String,
    pub methodology: Option<String>,
    pub sample_description: Option<String>,
    pub applicable_scope: Option<String>,
    pub limitations: Option<String>,
    pub verification_status: Option<String>,
}

/// 创建研究报告入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateResearchReportPayload {
    pub research_task_id: String,
    pub title: String,
    pub content: String,
}

/// 报告审核入参。
#[derive(Debug, Deserialize, Type)]
pub struct ReviewResearchReportPayload {
    pub id: String,
    pub expected_revision: i32,
    pub approved: bool,
}

/// 选题 ↔ 研究关联入参。
#[derive(Debug, Deserialize, Type)]
pub struct TopicLinkResearchPayload {
    pub topic_id: String,
    pub research_task_id: Option<String>,
    pub research_report_id: Option<String>,
    pub relation_type: Option<String>,
}

/// 创建研究主张入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateResearchClaimPayload {
    pub research_task_id: String,
    pub claim_text: String,
    pub confidence_level: Option<String>,
    pub limitations: Option<String>,
}

/// 主张-证据关联入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateClaimEvidenceLinkPayload {
    pub claim_id: String,
    pub evidence_id: String,
    pub support_type: String,
    pub relevance_note: Option<String>,
}

/// 移除主张-证据关联入参。
#[derive(Debug, Deserialize, Type)]
pub struct RemoveClaimEvidenceLinkPayload {
    pub claim_id: String,
    pub evidence_id: String,
}

/// 报告版本恢复入参（生成新版本，不覆盖历史版本）。
#[derive(Debug, Deserialize, Type)]
pub struct RestoreReportVersionPayload {
    pub id: String,
    pub source_version_id: String,
    pub created_by: Option<String>,
}

// ---------------------------------------------------------------------------
// 查询入参
// ---------------------------------------------------------------------------

/// 研究任务列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListResearchTasksQuery {
    pub project_id: Option<String>,
    pub task_status: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

/// 研究资料列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListResearchSourcesQuery {
    pub research_task_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

/// 研究证据列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListResearchEvidenceQuery {
    pub research_source_id: Option<String>,
    pub evidence_grade: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

/// 研究报告列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListResearchReportsQuery {
    pub research_task_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

// ---------------------------------------------------------------------------
// 映射辅助
// ---------------------------------------------------------------------------

fn task_dto(task: domain::research::ResearchTask) -> ResearchTaskDto {
    ResearchTaskDto {
        id: task.id,
        project_id: task.project_id,
        title: task.title,
        research_question: task.research_question,
        objective: task.objective,
        scope: task.scope,
        task_status: task.task_status.as_str().to_owned(),
        revision: i32::try_from(task.revision).unwrap_or(i32::MAX),
        created_at: task.created_at,
        updated_at: task.updated_at,
    }
}

fn source_dto(source: domain::research::ResearchSource) -> ResearchSourceDto {
    ResearchSourceDto {
        id: source.id,
        research_task_id: source.research_task_id,
        source_type: source.source_type,
        title: source.title,
        author: source.author,
        publisher: source.publisher,
        publication_date: source.publication_date,
        source_url: source.source_url,
        doi: source.doi,
        isbn: source.isbn,
        document_asset_id: source.document_asset_id,
        source_status: source.source_status,
        created_at: source.created_at,
        updated_at: source.updated_at,
    }
}

fn evidence_dto(evidence: domain::research::ResearchEvidence) -> ResearchEvidenceDto {
    ResearchEvidenceDto {
        id: evidence.id,
        research_source_id: evidence.research_source_id,
        evidence_grade: evidence.evidence_grade.as_str().to_owned(),
        methodology: evidence.methodology,
        sample_description: evidence.sample_description,
        applicable_scope: evidence.applicable_scope,
        limitations: evidence.limitations,
        verification_status: evidence.verification_status.as_str().to_owned(),
        created_at: evidence.created_at,
    }
}

fn report_dto(
    report: domain::research::ResearchReport,
    version: Option<domain::research::ResearchReportVersion>,
) -> ResearchReportDto {
    let version_number = version
        .as_ref()
        .map(|v| i32::try_from(v.version_number).unwrap_or(i32::MAX));
    let content = version.map(|v| v.content);
    ResearchReportDto {
        id: report.id,
        research_task_id: report.research_task_id,
        title: report.title,
        current_version_id: report.current_version_id,
        report_status: report.report_status.as_str().to_owned(),
        revision: i32::try_from(report.revision).unwrap_or(i32::MAX),
        version_number,
        content,
        created_at: report.created_at,
        updated_at: report.updated_at,
    }
}

fn claim_dto(claim: domain::research::ResearchClaim) -> ResearchClaimDto {
    ResearchClaimDto {
        id: claim.id,
        research_task_id: claim.research_task_id,
        claim_text: claim.claim_text,
        confidence_level: claim.confidence_level,
        verification_status: claim.verification_status.as_str().to_owned(),
        limitations: claim.limitations,
        created_at: claim.created_at,
        updated_at: claim.updated_at,
    }
}

fn claim_link_dto(link: domain::research::ClaimEvidenceLink) -> ClaimEvidenceLinkDto {
    ClaimEvidenceLinkDto {
        id: link.id,
        claim_id: link.claim_id,
        evidence_id: link.evidence_id,
        support_type: link.support_type.as_str().to_owned(),
        relevance_note: link.relevance_note,
    }
}

fn report_version_dto(
    version: domain::research::ResearchReportVersion,
) -> ResearchReportVersionDto {
    ResearchReportVersionDto {
        id: version.id,
        report_id: version.report_id,
        version_number: i32::try_from(version.version_number).unwrap_or(i32::MAX),
        content: version.content,
        restored_from_version_id: version.restored_from_version_id,
        created_by: version.created_by,
        created_at: version.created_at,
    }
}

fn parse_task_status(
    raw: Option<String>,
    trace: &TraceId,
) -> Result<Option<domain::research::ResearchTaskStatus>, AppError> {
    match raw {
        Some(value) => {
            let code = value.trim().to_owned();
            let status = domain::research::ResearchTaskStatus::from_code(&code)
                .ok_or_else(|| validation_failed("task_status", "研究任务状态不合法", trace))?;
            Ok(Some(status))
        }
        None => Ok(None),
    }
}

fn parse_grade(raw: Option<String>, trace: &TraceId) -> Result<Option<EvidenceGrade>, AppError> {
    match raw {
        Some(value) => {
            let code = value.trim().to_owned();
            let grade = EvidenceGrade::from_code(&code).ok_or_else(|| {
                validation_failed("evidence_grade", "证据等级必须为 A / B / C", trace)
            })?;
            Ok(Some(grade))
        }
        None => Ok(None),
    }
}

fn validation_failed(field: &str, reason: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        reason,
        Some(serde_json::json!({ "field": field })),
        trace.clone(),
    )
}

fn page_of(query: &ListResearchReportsQuery, trace: &TraceId) -> Result<ValidatedPage, AppError> {
    PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by.clone(),
        sort_order: query.sort_order,
    }
    .validated(trace)
}

// ---------------------------------------------------------------------------
// 研究任务命令
// ---------------------------------------------------------------------------

/// 分页查询研究任务。
#[tauri::command]
pub async fn research_task_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListResearchTasksQuery,
) -> Result<PageResult<ResearchTaskDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .task
        .list(
            &ResearchTaskListQuery {
                project_id: query.project_id,
                task_status: parse_task_status(query.task_status, &trace)?,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result.items.into_iter().map(task_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取研究任务。
#[tauri::command]
pub async fn research_task_get(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<ResearchTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let task = handles.task.get(&id, &trace).await?;
    Ok(task_dto(task))
}

/// 创建研究任务。
#[tauri::command]
pub async fn research_task_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateResearchTaskPayload,
) -> Result<ResearchTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let task = handles
        .task
        .create(
            CreateResearchTaskInput {
                project_id: payload.project_id,
                title: payload.title,
                research_question: payload.research_question,
                objective: payload.objective,
                scope: payload.scope,
            },
            &trace,
        )
        .await?;
    Ok(task_dto(task))
}

/// 编辑研究任务。
#[tauri::command]
pub async fn research_task_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateResearchTaskPayload,
) -> Result<ResearchTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let task = handles
        .task
        .update(
            UpdateResearchTaskInput {
                id: payload.id,
                expected_revision: i64::from(payload.expected_revision),
                title: payload.title,
                research_question: payload.research_question,
                objective: payload.objective,
                scope: payload.scope,
            },
            &trace,
        )
        .await?;
    Ok(task_dto(task))
}

// ---------------------------------------------------------------------------
// 研究资料命令
// ---------------------------------------------------------------------------

/// 分页查询研究资料。
#[tauri::command]
pub async fn research_source_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListResearchSourcesQuery,
) -> Result<PageResult<ResearchSourceDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .source
        .list(
            &ResearchSourceListQuery {
                research_task_id: query.research_task_id,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result.items.into_iter().map(source_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取研究资料。
#[tauri::command]
pub async fn research_source_get(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<ResearchSourceDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let source = handles.source.get(&id, &trace).await?;
    Ok(source_dto(source))
}

/// 创建研究资料。
#[tauri::command]
pub async fn research_source_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateResearchSourcePayload,
) -> Result<ResearchSourceDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let source = handles
        .source
        .create(
            CreateResearchSourceInput {
                research_task_id: payload.research_task_id,
                source_type: payload.source_type,
                title: payload.title,
                author: payload.author,
                publisher: payload.publisher,
                publication_date: payload.publication_date,
                source_url: payload.source_url,
                doi: payload.doi,
                isbn: payload.isbn,
                document_asset_id: payload.document_asset_id,
                source_status: payload.source_status,
            },
            &trace,
        )
        .await?;
    Ok(source_dto(source))
}

/// 编辑研究资料。
#[tauri::command]
pub async fn research_source_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateResearchSourcePayload,
) -> Result<ResearchSourceDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let source = handles
        .source
        .update(
            UpdateResearchSourceInput {
                id: payload.id,
                source_type: payload.source_type,
                title: payload.title,
                author: payload.author,
                publisher: payload.publisher,
                publication_date: payload.publication_date,
                source_url: payload.source_url,
                doi: payload.doi,
                isbn: payload.isbn,
                document_asset_id: payload.document_asset_id,
                source_status: payload.source_status,
            },
            &trace,
        )
        .await?;
    Ok(source_dto(source))
}

// ---------------------------------------------------------------------------
// 研究证据命令
// ---------------------------------------------------------------------------

/// 分页查询研究证据。
#[tauri::command]
pub async fn research_evidence_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListResearchEvidenceQuery,
) -> Result<PageResult<ResearchEvidenceDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .evidence
        .list(
            &ResearchEvidenceListQuery {
                research_source_id: query.research_source_id,
                evidence_grade: parse_grade(query.evidence_grade, &trace)?,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result.items.into_iter().map(evidence_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 创建研究证据。
#[tauri::command]
pub async fn research_evidence_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateResearchEvidencePayload,
) -> Result<ResearchEvidenceDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let evidence = handles
        .evidence
        .create(
            CreateResearchEvidenceInput {
                research_source_id: payload.research_source_id,
                evidence_grade: payload.evidence_grade,
                methodology: payload.methodology,
                sample_description: payload.sample_description,
                applicable_scope: payload.applicable_scope,
                limitations: payload.limitations,
                verification_status: payload.verification_status,
            },
            &trace,
        )
        .await?;
    Ok(evidence_dto(evidence))
}

// ---------------------------------------------------------------------------
// 研究报告命令
// ---------------------------------------------------------------------------

/// 分页查询研究报告（摘要，不带正文）。
#[tauri::command]
pub async fn research_report_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListResearchReportsQuery,
) -> Result<PageResult<ResearchReportDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let page = page_of(&query, &trace)?;

    let result = handles
        .report
        .list(
            &ResearchReportListQuery {
                research_task_id: query.research_task_id,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result
            .items
            .into_iter()
            .map(|report| report_dto(report, None))
            .collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取研究报告（携带当前版本号与正文）。
#[tauri::command]
pub async fn research_report_get(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<ResearchReportDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let report = handles.report.get(&id, &trace).await?;
    let version = match report.current_version_id.as_deref() {
        Some(version_id) => handles.report.find_version(version_id, &trace).await?,
        None => None,
    };
    Ok(report_dto(report, version))
}

/// 创建研究报告（同时写入版本 1）。
#[tauri::command]
pub async fn research_report_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateResearchReportPayload,
) -> Result<ResearchReportDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let report = handles
        .report
        .create(
            CreateResearchReportInput {
                research_task_id: payload.research_task_id,
                title: payload.title,
                content: payload.content,
            },
            &trace,
        )
        .await?;
    let version = match report.current_version_id.as_deref() {
        Some(version_id) => handles.report.find_version(version_id, &trace).await?,
        None => None,
    };
    Ok(report_dto(report, version))
}

/// 报告审核。
#[tauri::command]
pub async fn research_report_review(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ReviewResearchReportPayload,
) -> Result<ResearchReportDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let report = handles
        .report
        .review(
            ReviewResearchReportInput {
                id: payload.id,
                expected_revision: i64::from(payload.expected_revision),
                approved: payload.approved,
            },
            &trace,
        )
        .await?;
    Ok(report_dto(report, None))
}

// ---------------------------------------------------------------------------
// 选题 ↔ 研究关联命令
// ---------------------------------------------------------------------------

/// 关联选题与研究任务 / 报告（docs/17 §5.2）。
#[tauri::command]
pub async fn topic_link_research(
    state: tauri::State<'_, crate::state::AppState>,
    payload: TopicLinkResearchPayload,
) -> Result<TopicResearchLinkDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let link = handles
        .topic_link
        .link(
            TopicResearchLinkInput {
                topic_id: payload.topic_id,
                research_task_id: payload.research_task_id,
                research_report_id: payload.research_report_id,
                relation_type: payload.relation_type,
            },
            &trace,
        )
        .await?;
    Ok(TopicResearchLinkDto {
        id: link.id,
        topic_id: link.topic_id,
        research_task_id: link.research_task_id,
        research_report_id: link.research_report_id,
        relation_type: link.relation_type,
        created_at: link.created_at,
    })
}

// ---------------------------------------------------------------------------
// 研究主张命令（W0 裁决 W0-2027-01-02-04 §三）
// ---------------------------------------------------------------------------

/// 按研究任务列出主张。
#[tauri::command]
pub async fn research_claim_list(
    state: tauri::State<'_, crate::state::AppState>,
    research_task_id: String,
) -> Result<Vec<ResearchClaimDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let claims = handles
        .claim
        .list_by_task(&research_task_id, &trace)
        .await?;
    Ok(claims.into_iter().map(claim_dto).collect())
}

/// 创建研究主张。
#[tauri::command]
pub async fn research_claim_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateResearchClaimPayload,
) -> Result<ResearchClaimDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let input = CreateResearchClaimInput {
        research_task_id: payload.research_task_id,
        claim_text: payload.claim_text,
        confidence_level: payload.confidence_level,
        limitations: payload.limitations,
    };
    let claim = handles.claim.create(input, &trace).await?;
    Ok(claim_dto(claim))
}

/// 主张-证据关联。
#[tauri::command]
pub async fn research_claim_evidence_link_add(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateClaimEvidenceLinkPayload,
) -> Result<ClaimEvidenceLinkDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let input = CreateClaimEvidenceLinkInput {
        claim_id: payload.claim_id,
        evidence_id: payload.evidence_id,
        support_type: payload.support_type,
        relevance_note: payload.relevance_note,
    };
    let link = handles.link.add(input, &trace).await?;
    Ok(claim_link_dto(link))
}

/// 移除主张-证据关联。
#[tauri::command]
pub async fn research_claim_evidence_link_remove(
    state: tauri::State<'_, crate::state::AppState>,
    payload: RemoveClaimEvidenceLinkPayload,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let input = UnlinkClaimEvidenceInput {
        claim_id: payload.claim_id,
        evidence_id: payload.evidence_id,
    };
    handles.link.unlink(input, &trace).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 研究报告历史版本命令（只读 + 恢复为新版本）
// ---------------------------------------------------------------------------

/// 列出报告全部历史版本。
#[tauri::command]
pub async fn research_report_version_list(
    state: tauri::State<'_, crate::state::AppState>,
    report_id: String,
) -> Result<Vec<ResearchReportVersionDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let versions = handles.report.list_versions(&report_id).await?;
    Ok(versions.into_iter().map(report_version_dto).collect())
}

/// 按版本 id 读取历史版本。
#[tauri::command]
pub async fn research_report_version_get(
    state: tauri::State<'_, crate::state::AppState>,
    version_id: String,
) -> Result<ResearchReportVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let version = handles
        .report
        .find_version(&version_id, &trace)
        .await?
        .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
    Ok(report_version_dto(version))
}

/// 从历史版本恢复（生成新版本，不覆盖历史版本）。
#[tauri::command]
pub async fn research_report_version_restore(
    state: tauri::State<'_, crate::state::AppState>,
    payload: RestoreReportVersionPayload,
) -> Result<ResearchReportVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_research_handles(&state, &trace)?;
    let input = RestoreReportVersionInput {
        id: payload.id,
        source_version_id: payload.source_version_id,
        created_by: payload.created_by,
    };
    let restored = handles.report.restore_version(input, &trace).await?;
    Ok(report_version_dto(restored))
}
