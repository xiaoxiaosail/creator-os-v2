//! 账号 / 平台 IPC 命令（docs/17 §5.2：`platform_list`、`account_list / account_get /
//! account_create / account_update / account_archive`）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则与
//! 错误码由服务层返回，错误统一走 [`AppError`] 信封。

use application::{ArchiveAccountInput, CreateAccountInput, UpdateAccountInput};
use domain::account::{AccountListQuery, AccountStatus, CreatorAccount, Platform};
use serde::{Deserialize, Serialize};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult, SortOrder};
use shared::trace::TraceId;
use specta::Type;

use crate::state::{AccountHandles, AppState};

/// 平台字典条目 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct PlatformDto {
    pub id: String,
    pub platform_code: String,
    pub platform_name: String,
    pub platform_type: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 创作者账号 DTO。
#[derive(Debug, Clone, Serialize, Type)]
pub struct AccountDto {
    pub id: String,
    pub name: String,
    pub platform_id: String,
    pub account_identifier: Option<String>,
    pub account_type: Option<String>,
    pub homepage_url: Option<String>,
    pub positioning: Option<String>,
    pub content_direction: Option<String>,
    pub target_audience: Option<String>,
    pub content_style: Option<String>,
    pub operation_goal: Option<String>,
    pub business_goal: Option<String>,
    pub update_frequency: Option<String>,
    pub description: Option<String>,
    pub note: Option<String>,
    pub status: String,
    pub revision: i32,
    pub created_at: String,
    pub updated_at: String,
}

/// 创建账号入参。
#[derive(Debug, Deserialize, Type)]
pub struct CreateAccountPayload {
    pub name: String,
    pub platform_id: String,
    pub account_identifier: Option<String>,
    pub account_type: Option<String>,
    pub homepage_url: Option<String>,
    pub positioning: Option<String>,
    pub content_direction: Option<String>,
    pub target_audience: Option<String>,
    pub content_style: Option<String>,
    pub operation_goal: Option<String>,
    pub business_goal: Option<String>,
    pub update_frequency: Option<String>,
    pub description: Option<String>,
    pub note: Option<String>,
}

/// 编辑账号入参。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateAccountPayload {
    pub id: String,
    pub expected_revision: i32,
    pub name: Option<String>,
    pub account_type: Option<String>,
    pub homepage_url: Option<String>,
    pub positioning: Option<String>,
    pub content_direction: Option<String>,
    pub target_audience: Option<String>,
    pub content_style: Option<String>,
    pub operation_goal: Option<String>,
    pub business_goal: Option<String>,
    pub update_frequency: Option<String>,
    pub description: Option<String>,
    pub note: Option<String>,
}

/// 归档账号入参。
#[derive(Debug, Deserialize, Type)]
pub struct ArchiveAccountPayload {
    pub id: String,
    pub expected_revision: i32,
}

/// 账号列表查询入参。
#[derive(Debug, Deserialize, Type)]
pub struct ListAccountsQuery {
    pub platform_id: Option<String>,
    pub status: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

fn not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "账号服务尚未初始化",
        None,
        trace.clone(),
    )
}

fn resolve_handles<'a>(
    state: &'a tauri::State<'_, AppState>,
    trace: &TraceId,
) -> Result<&'a AccountHandles, AppError> {
    state
        .account_handles
        .as_ref()
        .ok_or_else(|| not_ready(trace))
}

fn platform_dto(platform: Platform) -> PlatformDto {
    PlatformDto {
        id: platform.id,
        platform_code: platform.platform_code,
        platform_name: platform.platform_name,
        platform_type: platform.platform_type,
        status: platform.status.as_str().to_owned(),
        created_at: platform.created_at,
        updated_at: platform.updated_at,
    }
}

fn account_dto(account: CreatorAccount) -> AccountDto {
    AccountDto {
        id: account.id,
        name: account.name,
        platform_id: account.platform_id,
        account_identifier: account.account_identifier,
        account_type: account.account_type,
        homepage_url: account.homepage_url,
        positioning: account.positioning,
        content_direction: account.content_direction,
        target_audience: account.target_audience,
        content_style: account.content_style,
        operation_goal: account.operation_goal,
        business_goal: account.business_goal,
        update_frequency: account.update_frequency,
        description: account.description,
        note: account.note,
        status: account.status.as_str().to_owned(),
        revision: i32::try_from(account.revision).unwrap_or(i32::MAX),
        created_at: account.created_at,
        updated_at: account.updated_at,
    }
}

/// 只读平台字典。
#[tauri::command]
pub async fn platform_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<PlatformDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_handles(&state, &trace)?;
    let platforms = handles.platform.list_active().await?;
    Ok(platforms.into_iter().map(platform_dto).collect())
}

/// 分页查询账号。
#[tauri::command]
pub async fn account_list(
    state: tauri::State<'_, AppState>,
    query: ListAccountsQuery,
) -> Result<PageResult<AccountDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_handles(&state, &trace)?;

    let status = match query.status {
        Some(raw) => Some(AccountStatus::from_code(raw.trim()).ok_or_else(|| {
            AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "账号状态不合法",
                Some(serde_json::json!({ "field": "status" })),
                trace.clone(),
            )
        })?),
        None => None,
    };
    let list_query = AccountListQuery {
        platform_id: query.platform_id,
        status,
    };
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles.account.list(&list_query, &page).await?;
    Ok(PageResult {
        items: result.items.into_iter().map(account_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取账号。
#[tauri::command]
pub async fn account_get(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<AccountDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_handles(&state, &trace)?;
    let account = handles.account.get(&id).await?;
    Ok(account_dto(account))
}

/// 创建账号。
#[tauri::command]
pub async fn account_create(
    state: tauri::State<'_, AppState>,
    payload: CreateAccountPayload,
) -> Result<AccountDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_handles(&state, &trace)?;
    let input = CreateAccountInput {
        name: payload.name,
        platform_id: payload.platform_id,
        account_identifier: payload.account_identifier,
        account_type: payload.account_type,
        homepage_url: payload.homepage_url,
        positioning: payload.positioning,
        content_direction: payload.content_direction,
        target_audience: payload.target_audience,
        content_style: payload.content_style,
        operation_goal: payload.operation_goal,
        business_goal: payload.business_goal,
        update_frequency: payload.update_frequency,
        description: payload.description,
        note: payload.note,
    };
    let account = handles.account.create(input).await?;
    Ok(account_dto(account))
}

/// 编辑账号。
#[tauri::command]
pub async fn account_update(
    state: tauri::State<'_, AppState>,
    payload: UpdateAccountPayload,
) -> Result<AccountDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_handles(&state, &trace)?;
    let input = UpdateAccountInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
        name: payload.name,
        account_type: payload.account_type,
        homepage_url: payload.homepage_url,
        positioning: payload.positioning,
        content_direction: payload.content_direction,
        target_audience: payload.target_audience,
        content_style: payload.content_style,
        operation_goal: payload.operation_goal,
        business_goal: payload.business_goal,
        update_frequency: payload.update_frequency,
        description: payload.description,
        note: payload.note,
    };
    let account = handles.account.update(input).await?;
    Ok(account_dto(account))
}

/// 归档账号。
#[tauri::command]
pub async fn account_archive(
    state: tauri::State<'_, AppState>,
    payload: ArchiveAccountPayload,
) -> Result<AccountDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_handles(&state, &trace)?;
    let input = ArchiveAccountInput {
        id: payload.id,
        expected_revision: i64::from(payload.expected_revision),
    };
    let account = handles.account.archive(input).await?;
    Ok(account_dto(account))
}
