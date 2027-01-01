//! AI 任务面板 IPC 命令（docs/05 §8.1–8.8、docs/10 §8.1）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、
//! 状态机与可见性裁剪由服务层返回。领取（claim）与结果回传（submit_result）属于
//! MCP 客户端通道，由后续 MCP 执行器接入本服务，本卡不暴露对应命令。

use application::{CreateAiTaskInput, ReviewDecisionInput};
use domain::ai_task::ContextResourceInput;
use domain::repository::AiTaskRecord;
use domain::status::AiTaskStatus;
use serde::Deserialize;
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult, SortOrder, ValidatedPage};
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_ai_task_handles;

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// AI 任务上下文资源条目（创建时勾选；排除与非法引用由服务层裁剪）。
#[derive(Debug, Deserialize, Type)]
pub struct ContextResourcePayload {
    pub uri: String,
    pub object_type: String,
    pub object_id: String,
    pub title: Option<String>,
    pub included: bool,
}

/// 创建 AI 任务入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateAiTaskPayload {
    pub task_name: String,
    pub task_type: String,
    pub connection_type: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub source_module: String,
    pub source_object_type: Option<String>,
    pub source_object_id: Option<String>,
    pub related_project_id: Option<String>,
    pub priority: Option<i32>,
    pub input_summary: Option<String>,
    pub resources: Vec<ContextResourcePayload>,
    pub created_by: Option<String>,
}

/// AI 任务列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListAiTasksQuery {
    pub task_status: Option<String>,
    pub task_type: Option<String>,
    pub related_project_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

/// AI 任务 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct AiTaskDto {
    pub id: String,
    pub task_name: String,
    pub task_type: String,
    pub connection_type: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub client_id: Option<String>,
    pub source_module: String,
    pub source_object_type: Option<String>,
    pub source_object_id: Option<String>,
    pub related_project_id: Option<String>,
    pub task_status: String,
    pub priority: i32,
    pub input_summary: Option<String>,
    pub input_reference: Option<String>,
    pub created_by: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn task_dto(task: AiTaskRecord) -> AiTaskDto {
    AiTaskDto {
        id: task.id,
        task_name: task.task_name,
        task_type: task.task_type,
        connection_type: task.connection_type,
        provider_id: task.provider_id,
        model_id: task.model_id,
        client_id: task.client_id,
        source_module: task.source_module,
        source_object_type: task.source_object_type,
        source_object_id: task.source_object_id,
        related_project_id: task.related_project_id,
        task_status: task.status.as_str().to_owned(),
        priority: task.priority,
        input_summary: task.input_summary,
        input_reference: task.input_reference,
        created_by: task.created_by,
        started_at: task.started_at,
        completed_at: task.completed_at,
        created_at: task.created_at,
        updated_at: task.updated_at,
    }
}

fn page_of(query: &ListAiTasksQuery, trace: &TraceId) -> Result<ValidatedPage, AppError> {
    PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by.clone(),
        sort_order: query.sort_order,
    }
    .validated(trace)
}

fn parse_status(code: Option<&str>, trace: &TraceId) -> Result<Option<AiTaskStatus>, AppError> {
    match code {
        Some(code) => AiTaskStatus::from_code(code).map(Some).ok_or_else(|| {
            AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "未知任务状态",
                Some(serde_json::json!({ "field": "task_status" })),
                trace.clone(),
            )
        }),
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

/// 创建待提交（`pending_submit`）AI 任务。
#[tauri::command]
pub async fn ai_task_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateAiTaskPayload,
) -> Result<AiTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ai_task_handles(&state, &trace)?;

    let resources = payload
        .resources
        .into_iter()
        .map(|r| ContextResourceInput {
            uri: r.uri,
            object_type: r.object_type,
            object_id: r.object_id,
            title: r.title,
            included: r.included,
        })
        .collect();

    let task = handles
        .task
        .create_task(
            CreateAiTaskInput {
                task_name: payload.task_name,
                task_type: payload.task_type,
                connection_type: payload.connection_type,
                provider_id: payload.provider_id,
                model_id: payload.model_id,
                source_module: payload.source_module,
                source_object_type: payload.source_object_type,
                source_object_id: payload.source_object_id,
                related_project_id: payload.related_project_id,
                priority: payload.priority,
                input_summary: payload.input_summary,
                resources,
                created_by: payload.created_by,
            },
            &trace,
        )
        .await?;

    Ok(task_dto(task))
}

/// 用户确认提交：`pending_submit → submitted`。
#[tauri::command]
pub async fn ai_task_submit(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<AiTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ai_task_handles(&state, &trace)?;
    let task = handles.task.submit_task(&id, &trace).await?;
    Ok(task_dto(task))
}

/// 分页查询 AI 任务（面板视图，不做 MCP 客户端可见性裁剪）。
#[tauri::command]
pub async fn ai_task_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListAiTasksQuery,
) -> Result<PageResult<AiTaskDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ai_task_handles(&state, &trace)?;
    let page = page_of(&query, &trace)?;
    let filter = domain::repository::AiTaskListFilter {
        task_status: parse_status(query.task_status.as_deref(), &trace)?,
        task_type: query.task_type,
        related_project_id: query.related_project_id,
    };

    let result = handles.task.list(&filter, &page).await?;
    Ok(PageResult {
        items: result.items.into_iter().map(task_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 ID 读取 AI 任务。
#[tauri::command]
pub async fn ai_task_get(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<AiTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ai_task_handles(&state, &trace)?;
    let task = handles.task.get(&id, &trace).await?;
    Ok(task_dto(task))
}

// ---------------------------------------------------------------------------
// 产出物审核与写回（W3-03）
// ---------------------------------------------------------------------------

/// 审核结论入参（接受 / 部分接受 / 拒绝）。
#[derive(Debug, Deserialize, Type)]
pub struct ReviewDecisionPayload {
    pub task_id: String,
    pub run_id: Option<String>,
    pub artifact_id: Option<String>,
    pub action: String,
    pub reviewer_id: Option<String>,
    pub comment: Option<String>,
    #[serde(default)]
    pub accepted_items: Vec<String>,
}

/// 审核结论结果 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ReviewDecisionDto {
    pub task: AiTaskDto,
    pub approval_id: String,
    pub approval_status: String,
    pub review_comment: Option<String>,
    pub artifact_id: String,
    pub artifact_review_status: String,
}

/// 写回结果 DTO（生成的不可变新版本定位）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct WritebackOutcomeDto {
    pub target_object_type: String,
    pub target_object_id: String,
    pub new_version_id: String,
    pub new_version_number: i32,
}

/// 记录一次人工审核结论（接受 / 部分接受 / 拒绝）。
#[tauri::command]
pub async fn ai_task_approval_decide(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ReviewDecisionPayload,
) -> Result<ReviewDecisionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ai_task_handles(&state, &trace)?;

    let outcome = handles
        .review
        .decide(
            ReviewDecisionInput {
                task_id: payload.task_id,
                run_id: payload.run_id,
                artifact_id: payload.artifact_id,
                action: payload.action,
                reviewer_id: payload.reviewer_id,
                comment: payload.comment,
                accepted_items: payload.accepted_items,
            },
            &trace,
        )
        .await?;

    Ok(ReviewDecisionDto {
        task: task_dto(outcome.task),
        approval_id: outcome.approval.id,
        approval_status: outcome.approval.approval_status.as_str().to_owned(),
        review_comment: outcome.approval.review_comment,
        artifact_id: outcome.artifact.id,
        artifact_review_status: outcome.artifact.review_status.as_str().to_owned(),
    })
}

/// 经 W2 公开服务把已通过验收的产出物写回业务表，生成不可变新版本。
#[tauri::command]
pub async fn ai_task_review_writeback(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<WritebackOutcomeDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_ai_task_handles(&state, &trace)?;
    let outcome = handles.review.writeback(&id, &trace).await?;

    Ok(WritebackOutcomeDto {
        target_object_type: outcome.target_object_type,
        target_object_id: outcome.target_object_id,
        new_version_id: outcome.new_version_id,
        new_version_number: i32::try_from(outcome.new_version_number).unwrap_or(i32::MAX),
    })
}
