//! 内容项目 IPC 命令（docs/17 §5.2：`project_list / project_get / project_create /
//! project_update / project_archive / project_stage_advance / project_task_list /
//! project_task_create / project_task_update / project_note_list / project_note_create`）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则与
//! 错误码由服务层返回，错误统一走 [`AppError`] 信封。

use application::{
    AdvanceStageInput, ArchiveProjectInput, CreateNoteInput, CreateProjectInput, CreateTaskInput,
    UpdateProjectInput, UpdateTaskInput,
};
use domain::project::{
    ContentProject, ProjectListQuery, ProjectNote, ProjectStage, ProjectStatus, ProjectTask,
};
use serde::{Deserialize, Serialize};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult, SortOrder};
use shared::trace::TraceId;
use specta::Type;

use crate::state::{resolve_project_handles, AppState};

/// 项目 DTO（不暴露软删除时间戳）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProjectDto {
    pub id: String,
    pub project_code: String,
    pub project_name: String,
    pub creator_account_id: String,
    pub platform_id: String,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub primary_goal: Option<String>,
    pub target_audience: Option<String>,
    pub project_status: String,
    pub current_stage: String,
    pub planned_publish_at: Option<String>,
    pub actual_publish_at: Option<String>,
    pub revision: i32,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

/// 项目任务 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProjectTaskDto {
    pub id: String,
    pub project_id: String,
    pub task_name: String,
    pub task_type: Option<String>,
    pub task_status: String,
    pub priority: Option<String>,
    pub due_at: Option<String>,
    pub assigned_to: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 项目备注 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProjectNoteDto {
    pub id: String,
    pub project_id: String,
    pub content: String,
    pub note_type: Option<String>,
    pub created_at: String,
}

/// 创建项目入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateProjectPayload {
    pub project_name: String,
    pub creator_account_id: String,
    pub platform_id: String,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub primary_goal: Option<String>,
    pub target_audience: Option<String>,
    pub planned_publish_at: Option<String>,
}

/// 编辑项目入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateProjectPayload {
    pub id: String,
    pub expected_revision: i32,
    pub project_name: Option<String>,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub primary_goal: Option<String>,
    pub target_audience: Option<String>,
    pub planned_publish_at: Option<String>,
}

/// 归档项目入参。
#[derive(Debug, Deserialize, Type)]
pub struct ArchiveProjectPayload {
    pub id: String,
    pub expected_revision: i32,
}

/// 阶段推进入参。
#[derive(Debug, Deserialize, Type)]
pub struct AdvanceStagePayload {
    pub id: String,
    pub expected_revision: i32,
    pub target_stage: Option<String>,
}

/// 项目列表查询入参。
#[derive(Debug, Deserialize, Type)]
pub struct ListProjectsQuery {
    pub creator_account_id: Option<String>,
    pub platform_id: Option<String>,
    pub project_status: Option<String>,
    pub stage: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

/// 创建项目任务入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateTaskPayload {
    pub project_id: String,
    pub task_name: String,
    pub task_type: Option<String>,
    pub priority: Option<String>,
    pub due_at: Option<String>,
    pub assigned_to: Option<String>,
}

/// 编辑项目任务入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateTaskPayload {
    pub id: String,
    pub task_name: Option<String>,
    pub task_status: Option<String>,
    pub priority: Option<String>,
    pub due_at: Option<String>,
    pub assigned_to: Option<String>,
}

/// 创建项目备注入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateNotePayload {
    pub project_id: String,
    pub content: String,
    pub note_type: Option<String>,
}

fn project_dto(project: ContentProject) -> ProjectDto {
    ProjectDto {
        id: project.id,
        project_code: project.project_code,
        project_name: project.project_name,
        creator_account_id: project.creator_account_id,
        platform_id: project.platform_id,
        description: project.description,
        content_type: project.content_type,
        primary_goal: project.primary_goal,
        target_audience: project.target_audience,
        project_status: project.project_status.as_str().to_owned(),
        current_stage: project.current_stage.as_str().to_owned(),
        planned_publish_at: project.planned_publish_at,
        actual_publish_at: project.actual_publish_at,
        revision: i32::try_from(project.revision).unwrap_or(i32::MAX),
        created_at: project.created_at,
        updated_at: project.updated_at,
        archived_at: project.archived_at,
    }
}

fn task_dto(task: ProjectTask) -> ProjectTaskDto {
    ProjectTaskDto {
        id: task.id,
        project_id: task.project_id,
        task_name: task.task_name,
        task_type: task.task_type,
        task_status: task.task_status.as_str().to_owned(),
        priority: task.priority,
        due_at: task.due_at,
        assigned_to: task.assigned_to,
        created_at: task.created_at,
        updated_at: task.updated_at,
    }
}

fn note_dto(note: ProjectNote) -> ProjectNoteDto {
    ProjectNoteDto {
        id: note.id,
        project_id: note.project_id,
        content: note.content,
        note_type: note.note_type,
        created_at: note.created_at,
    }
}

fn parse_status(raw: Option<String>, trace: &TraceId) -> Result<Option<ProjectStatus>, AppError> {
    match raw {
        Some(value) => {
            let code = value.trim().to_owned();
            let status = ProjectStatus::from_code(&code).ok_or_else(|| {
                AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "项目状态不合法",
                    Some(serde_json::json!({ "field": "project_status", "value": code })),
                    trace.clone(),
                )
            })?;
            Ok(Some(status))
        }
        None => Ok(None),
    }
}

fn parse_stage(raw: Option<String>, trace: &TraceId) -> Result<Option<ProjectStage>, AppError> {
    match raw {
        Some(value) => {
            let code = value.trim().to_owned();
            let stage = ProjectStage::from_code(&code).ok_or_else(|| {
                AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "阶段代码不合法",
                    Some(serde_json::json!({ "field": "stage", "value": code })),
                    trace.clone(),
                )
            })?;
            Ok(Some(stage))
        }
        None => Ok(None),
    }
}

/// 分页查询项目。
#[tauri::command]
pub async fn project_list(
    state: tauri::State<'_, AppState>,
    query: ListProjectsQuery,
) -> Result<PageResult<ProjectDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;

    let project_status = parse_status(query.project_status, &trace)?;
    let stage = parse_stage(query.stage, &trace)?;
    let list_query = ProjectListQuery {
        creator_account_id: query.creator_account_id,
        platform_id: query.platform_id,
        project_status,
        stage,
    };
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles.project.list(&list_query, &page).await?;
    Ok(PageResult {
        items: result.items.into_iter().map(project_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取项目。
#[tauri::command]
pub async fn project_get(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<ProjectDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let project = handles.project.get(&id, &trace).await?;
    Ok(project_dto(project))
}

/// 创建项目。
#[tauri::command]
pub async fn project_create(
    state: tauri::State<'_, AppState>,
    payload: CreateProjectPayload,
) -> Result<ProjectDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let input = CreateProjectInput {
        project_name: payload.project_name,
        creator_account_id: payload.creator_account_id,
        platform_id: payload.platform_id,
        description: payload.description,
        content_type: payload.content_type,
        primary_goal: payload.primary_goal,
        target_audience: payload.target_audience,
        planned_publish_at: payload.planned_publish_at,
    };
    let project = handles.project.create(input, &trace).await?;
    Ok(project_dto(project))
}

/// 编辑项目。
#[tauri::command]
pub async fn project_update(
    state: tauri::State<'_, AppState>,
    payload: UpdateProjectPayload,
) -> Result<ProjectDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let input = UpdateProjectInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
        project_name: payload.project_name,
        description: payload.description,
        content_type: payload.content_type,
        primary_goal: payload.primary_goal,
        target_audience: payload.target_audience,
        planned_publish_at: payload.planned_publish_at,
    };
    let project = handles.project.update(input, &trace).await?;
    Ok(project_dto(project))
}

/// 归档项目。
#[tauri::command]
pub async fn project_archive(
    state: tauri::State<'_, AppState>,
    payload: ArchiveProjectPayload,
) -> Result<ProjectDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let input = ArchiveProjectInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
    };
    let project = handles.project.archive(input, &trace).await?;
    Ok(project_dto(project))
}

/// 推进项目阶段。
#[tauri::command]
pub async fn project_stage_advance(
    state: tauri::State<'_, AppState>,
    payload: AdvanceStagePayload,
) -> Result<ProjectDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let input = AdvanceStageInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
        target_stage: payload.target_stage,
    };
    let project = handles.project.advance_stage(input, &trace).await?;
    Ok(project_dto(project))
}

/// 列出项目任务。
#[tauri::command]
pub async fn project_task_list(
    state: tauri::State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ProjectTaskDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let tasks = handles.project.list_tasks(&project_id).await?;
    Ok(tasks.into_iter().map(task_dto).collect())
}

/// 创建项目任务。
#[tauri::command]
pub async fn project_task_create(
    state: tauri::State<'_, AppState>,
    payload: CreateTaskPayload,
) -> Result<ProjectTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let input = CreateTaskInput {
        project_id: payload.project_id,
        task_name: payload.task_name,
        task_type: payload.task_type,
        priority: payload.priority,
        due_at: payload.due_at,
        assigned_to: payload.assigned_to,
    };
    let task = handles.project.create_task(input, &trace).await?;
    Ok(task_dto(task))
}

/// 编辑项目任务。
#[tauri::command]
pub async fn project_task_update(
    state: tauri::State<'_, AppState>,
    payload: UpdateTaskPayload,
) -> Result<ProjectTaskDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let input = UpdateTaskInput {
        id: payload.id,
        task_name: payload.task_name,
        task_status: payload.task_status,
        priority: payload.priority,
        due_at: payload.due_at,
        assigned_to: payload.assigned_to,
    };
    let task = handles.project.update_task(input, &trace).await?;
    Ok(task_dto(task))
}

/// 列出项目备注。
#[tauri::command]
pub async fn project_note_list(
    state: tauri::State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ProjectNoteDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let notes = handles.project.list_notes(&project_id).await?;
    Ok(notes.into_iter().map(note_dto).collect())
}

/// 创建项目备注。
#[tauri::command]
pub async fn project_note_create(
    state: tauri::State<'_, AppState>,
    payload: CreateNotePayload,
) -> Result<ProjectNoteDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_project_handles(&state, &trace)?;
    let input = CreateNoteInput {
        project_id: payload.project_id,
        content: payload.content,
        note_type: payload.note_type,
    };
    let note = handles.project.create_note(input, &trace).await?;
    Ok(note_dto(note))
}
