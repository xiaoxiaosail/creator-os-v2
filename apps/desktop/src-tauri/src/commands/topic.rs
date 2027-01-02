//! 选题 / 灵感 IPC 命令（docs/17 §5.2：灵感 CRUD / 归档、灵感转选题、选题 CRUD / 归档、
//! 选题转项目）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则与
//! 错误码由服务层返回，错误统一走 [`AppError`] 信封。

use application::{
    ArchiveInspirationInput, ArchiveTopicInput, ConvertInspirationInput,
    ConvertTopicToProjectInput, CreateInspirationInput, CreateTopicInput, LinkTopicProjectInput,
    UnlinkTopicProjectInput, UpdateInspirationInput, UpdateTopicInput,
};
use domain::project::ContentProject;
use domain::topic::TopicStatus;
use serde::{Deserialize, Serialize};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult, SortOrder};
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_topic_handles;

/// 灵感 DTO（不暴露软删除时间戳）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct InspirationDto {
    pub id: String,
    pub title: String,
    pub content: Option<String>,
    pub source_type: Option<String>,
    pub source_url: Option<String>,
    pub captured_at: Option<String>,
    pub created_at: String,
}

/// 选题 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct TopicDto {
    pub id: String,
    pub title: String,
    pub core_angle: Option<String>,
    pub target_audience: Option<String>,
    pub audience_need: Option<String>,
    pub content_value: Option<String>,
    pub differentiation: Option<String>,
    pub content_type: Option<String>,
    pub marketing_goal: Option<String>,
    pub priority: Option<String>,
    pub topic_status: String,
    pub revision: i32,
    pub created_at: String,
    pub updated_at: String,
}

/// 选题转项目后返回的项目摘要 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ConvertedProjectDto {
    pub id: String,
    pub project_name: String,
    pub creator_account_id: String,
    pub platform_id: String,
    pub content_type: Option<String>,
    pub target_audience: Option<String>,
}

/// 选题 ↔ 项目关联 DTO（W0 裁决 W0-2027-01-02-04 §一）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct TopicProjectLinkDto {
    pub id: String,
    pub topic_id: String,
    pub project_id: String,
    pub relation_type: String,
}

// ---------------------------------------------------------------------------
// 灵感入参
// ---------------------------------------------------------------------------

/// 创建灵感入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateInspirationPayload {
    pub title: String,
    pub content: Option<String>,
    pub source_type: Option<String>,
    pub source_url: Option<String>,
    pub captured_at: Option<String>,
}

/// 编辑灵感入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateInspirationPayload {
    pub id: String,
    pub expected_revision: i32,
    pub title: Option<String>,
    pub content: Option<String>,
    pub source_type: Option<String>,
    pub source_url: Option<String>,
    pub captured_at: Option<String>,
}

/// 归档灵感入参。
#[derive(Debug, Deserialize, Type)]
pub struct ArchiveInspirationPayload {
    pub id: String,
    pub expected_revision: i32,
}

// ---------------------------------------------------------------------------
// 选题入参
// ---------------------------------------------------------------------------

/// 创建选题入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateTopicPayload {
    pub title: String,
    pub core_angle: Option<String>,
    pub target_audience: Option<String>,
    pub audience_need: Option<String>,
    pub content_value: Option<String>,
    pub differentiation: Option<String>,
    pub content_type: Option<String>,
    pub marketing_goal: Option<String>,
    pub priority: Option<String>,
}

/// 编辑选题入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateTopicPayload {
    pub id: String,
    pub expected_revision: i32,
    pub title: Option<String>,
    pub core_angle: Option<String>,
    pub target_audience: Option<String>,
    pub audience_need: Option<String>,
    pub content_value: Option<String>,
    pub differentiation: Option<String>,
    pub content_type: Option<String>,
    pub marketing_goal: Option<String>,
    pub priority: Option<String>,
}

/// 归档选题入参。
#[derive(Debug, Deserialize, Type)]
pub struct ArchiveTopicPayload {
    pub id: String,
    pub expected_revision: i32,
}

/// 灵感转选题入参。
#[derive(Debug, Deserialize, Type)]
pub struct ConvertInspirationPayload {
    pub inspiration_id: String,
    pub title: Option<String>,
    pub core_angle: Option<String>,
}

/// 选题转项目入参。
#[derive(Debug, Deserialize, Type)]
pub struct ConvertTopicToProjectPayload {
    pub topic_id: String,
    pub project_name: Option<String>,
    pub creator_account_id: String,
    pub platform_id: String,
}

/// 选题关联到项目入参。
#[derive(Debug, Deserialize, Type)]
pub struct LinkTopicProjectPayload {
    pub topic_id: String,
    pub project_id: String,
    pub relation_type: Option<String>,
}

/// 移除选题-项目关联入参。
#[derive(Debug, Deserialize, Type)]
pub struct UnlinkTopicProjectPayload {
    pub topic_id: String,
    pub project_id: String,
}

// ---------------------------------------------------------------------------
// 查询入参
// ---------------------------------------------------------------------------

/// 灵感列表查询入参。
#[derive(Debug, Deserialize, Type)]
pub struct ListInspirationsQuery {
    pub source_type: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

/// 选题列表查询入参。
#[derive(Debug, Deserialize, Type)]
pub struct ListTopicsQuery {
    pub topic_status: Option<String>,
    pub priority: Option<String>,
    pub content_type: Option<String>,
    pub project_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

// ---------------------------------------------------------------------------
// DTO 映射
// ---------------------------------------------------------------------------

fn inspiration_dto(inspiration: domain::topic::Inspiration) -> InspirationDto {
    InspirationDto {
        id: inspiration.id,
        title: inspiration.title,
        content: inspiration.content,
        source_type: inspiration.source_type,
        source_url: inspiration.source_url,
        captured_at: inspiration.captured_at,
        created_at: inspiration.created_at,
    }
}

fn topic_dto(topic: domain::topic::Topic) -> TopicDto {
    TopicDto {
        id: topic.id,
        title: topic.title,
        core_angle: topic.core_angle,
        target_audience: topic.target_audience,
        audience_need: topic.audience_need,
        content_value: topic.content_value,
        differentiation: topic.differentiation,
        content_type: topic.content_type,
        marketing_goal: topic.marketing_goal,
        priority: topic.priority,
        topic_status: topic.topic_status.as_str().to_owned(),
        revision: i32::try_from(topic.revision).unwrap_or(i32::MAX),
        created_at: topic.created_at,
        updated_at: topic.updated_at,
    }
}

fn project_dto(project: &ContentProject) -> ConvertedProjectDto {
    ConvertedProjectDto {
        id: project.id.clone(),
        project_name: project.project_name.clone(),
        creator_account_id: project.creator_account_id.clone(),
        platform_id: project.platform_id.clone(),
        content_type: project.content_type.clone(),
        target_audience: project.target_audience.clone(),
    }
}

fn parse_topic_status(
    raw: Option<String>,
    trace: &TraceId,
) -> Result<Option<TopicStatus>, AppError> {
    match raw {
        Some(value) => {
            let code = value.trim().to_owned();
            let status = TopicStatus::from_code(&code).ok_or_else(|| {
                AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "选题状态不合法",
                    Some(serde_json::json!({ "field": "topic_status", "value": code })),
                    trace.clone(),
                )
            })?;
            Ok(Some(status))
        }
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// 灵感命令
// ---------------------------------------------------------------------------

/// 分页查询灵感。
#[tauri::command]
pub async fn inspiration_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListInspirationsQuery,
) -> Result<PageResult<InspirationDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;

    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .inspiration
        .list(
            &domain::topic::InspirationListQuery {
                source_type: query.source_type,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result.items.into_iter().map(inspiration_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取灵感。
#[tauri::command]
pub async fn inspiration_get(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<InspirationDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let inspiration = handles.inspiration.get(&id, &trace).await?;
    Ok(inspiration_dto(inspiration))
}

/// 创建灵感。
#[tauri::command]
pub async fn inspiration_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateInspirationPayload,
) -> Result<InspirationDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = CreateInspirationInput {
        title: payload.title,
        content: payload.content,
        source_type: payload.source_type,
        source_url: payload.source_url,
        captured_at: payload.captured_at,
    };
    let inspiration = handles.inspiration.create(input, &trace).await?;
    Ok(inspiration_dto(inspiration))
}

/// 编辑灵感。
#[tauri::command]
pub async fn inspiration_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateInspirationPayload,
) -> Result<InspirationDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = UpdateInspirationInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
        title: payload.title,
        content: payload.content,
        source_type: payload.source_type,
        source_url: payload.source_url,
        captured_at: payload.captured_at,
    };
    let inspiration = handles.inspiration.update(input, &trace).await?;
    Ok(inspiration_dto(inspiration))
}

/// 归档灵感。
#[tauri::command]
pub async fn inspiration_archive(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ArchiveInspirationPayload,
) -> Result<InspirationDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = ArchiveInspirationInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
    };
    let inspiration = handles.inspiration.archive(input, &trace).await?;
    Ok(inspiration_dto(inspiration))
}

/// 灵感转选题（保留原灵感与关联）。
#[tauri::command]
pub async fn inspiration_convert_to_topic(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ConvertInspirationPayload,
) -> Result<TopicDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = ConvertInspirationInput {
        inspiration_id: payload.inspiration_id,
        title: payload.title,
        core_angle: payload.core_angle,
    };
    let topic = handles.topic.convert_inspiration(input, &trace).await?;
    Ok(topic_dto(topic))
}

// ---------------------------------------------------------------------------
// 选题命令
// ---------------------------------------------------------------------------

/// 分页查询选题。
#[tauri::command]
pub async fn topic_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListTopicsQuery,
) -> Result<PageResult<TopicDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;

    let status = parse_topic_status(query.topic_status, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .topic
        .list(
            &domain::topic::TopicListQuery {
                topic_status: status,
                priority: query.priority,
                content_type: query.content_type,
                project_id: query.project_id,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result.items.into_iter().map(topic_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取选题。
#[tauri::command]
pub async fn topic_get(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<TopicDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let topic = handles.topic.get(&id, &trace).await?;
    Ok(topic_dto(topic))
}

/// 创建选题。
#[tauri::command]
pub async fn topic_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateTopicPayload,
) -> Result<TopicDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = CreateTopicInput {
        title: payload.title,
        core_angle: payload.core_angle,
        target_audience: payload.target_audience,
        audience_need: payload.audience_need,
        content_value: payload.content_value,
        differentiation: payload.differentiation,
        content_type: payload.content_type,
        marketing_goal: payload.marketing_goal,
        priority: payload.priority,
    };
    let topic = handles.topic.create(input, &trace).await?;
    Ok(topic_dto(topic))
}

/// 编辑选题。
#[tauri::command]
pub async fn topic_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateTopicPayload,
) -> Result<TopicDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = UpdateTopicInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
        title: payload.title,
        core_angle: payload.core_angle,
        target_audience: payload.target_audience,
        audience_need: payload.audience_need,
        content_value: payload.content_value,
        differentiation: payload.differentiation,
        content_type: payload.content_type,
        marketing_goal: payload.marketing_goal,
        priority: payload.priority,
    };
    let topic = handles.topic.update(input, &trace).await?;
    Ok(topic_dto(topic))
}

/// 归档选题。
#[tauri::command]
pub async fn topic_archive(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ArchiveTopicPayload,
) -> Result<TopicDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = ArchiveTopicInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
    };
    let topic = handles.topic.archive(input, &trace).await?;
    Ok(topic_dto(topic))
}

/// 选题转项目（保留选题记录与关联）。
#[tauri::command]
pub async fn topic_convert_to_project(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ConvertTopicToProjectPayload,
) -> Result<ConvertedProjectDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = ConvertTopicToProjectInput {
        topic_id: payload.topic_id,
        project_name: payload.project_name,
        creator_account_id: payload.creator_account_id,
        platform_id: payload.platform_id,
    };
    let project = handles.topic.convert_to_project(input, &trace).await?;
    Ok(project_dto(&project))
}

/// 选题关联到项目。
#[tauri::command]
pub async fn topic_link_project(
    state: tauri::State<'_, crate::state::AppState>,
    payload: LinkTopicProjectPayload,
) -> Result<TopicProjectLinkDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = LinkTopicProjectInput {
        topic_id: payload.topic_id,
        project_id: payload.project_id,
        relation_type: payload.relation_type,
    };
    let link = handles.topic.link_project(input, &trace).await?;
    Ok(TopicProjectLinkDto {
        id: link.id,
        topic_id: link.topic_id,
        project_id: link.project_id,
        relation_type: link.relation_type,
    })
}

/// 移除选题-项目关联。
#[tauri::command]
pub async fn topic_unlink_project(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UnlinkTopicProjectPayload,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = resolve_topic_handles(&state, &trace)?;
    let input = UnlinkTopicProjectInput {
        topic_id: payload.topic_id,
        project_id: payload.project_id,
    };
    handles.topic.unlink_project(input, &trace).await?;
    Ok(())
}
