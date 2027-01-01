//! 执行前审批 IPC 命令（docs/09 §7.1：`ai_approval_list / ai_approval_get /
//! ai_approval_decide / ai_approval_cancel`）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；状态机、
//! 销毁口径、哈希 / 版本校验与错误码由服务层返回，错误统一走 [`AppError`] 信封。

use application::ApprovalDecision;
use domain::repository::ApprovalListQuery;
use domain::status::ApprovalStatus;
use serde::{Deserialize, Serialize};
use shared::error::{AppError, ErrorCode};
use shared::time::current_local_date;
use shared::trace::TraceId;
use specta::Type;

use crate::state::{resolve_approval_handles, AppState};

/// 审批记录 DTO（销毁后载荷为空，仅留最小元数据；docs/09 §3.4）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ApprovalDto {
    pub id: String,
    pub task_id: String,
    pub task_run_id: Option<String>,
    pub operation_type: String,
    pub target_object_type: String,
    pub target_object_id: Option<String>,
    pub proposed_change_reference: Option<String>,
    pub status: String,
    pub approver_id: Option<String>,
    pub approval_comment: Option<String>,
    pub approval_date: String,
    pub reviewed_at: Option<String>,
    pub approved_at: Option<String>,
    pub destroyed_at: Option<String>,
    pub created_at: String,
}

/// 审批列表查询入参（docs/09 §3.3 今日 / 历史分组、§7.1 筛选）。
#[derive(Debug, Deserialize, Type)]
pub struct ListApprovalsQuery {
    /// `today` / `history` / `all`；缺省 `all`。
    pub scope: Option<String>,
    pub status: Option<String>,
    pub operation_type: Option<String>,
    pub task_id: Option<String>,
    pub limit: Option<u32>,
}

/// 审批决策入参。
#[derive(Debug, Deserialize, Type)]
pub struct DecideApprovalPayload {
    pub id: String,
    /// `approve` / `reject` / `request_change`。
    pub decision: String,
    pub approver_id: Option<String>,
    pub comment: Option<String>,
}

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;

fn approval_dto(record: domain::repository::AiApprovalRecord) -> ApprovalDto {
    ApprovalDto {
        id: record.id,
        task_id: record.task_id,
        task_run_id: record.task_run_id,
        operation_type: record.operation_type,
        target_object_type: record.target_object_type,
        target_object_id: record.target_object_id,
        proposed_change_reference: record.proposed_change_reference,
        status: record.status.as_str().to_owned(),
        approver_id: record.approver_id,
        approval_comment: record.approval_comment,
        approval_date: record.approval_date,
        reviewed_at: record.reviewed_at,
        approved_at: record.approved_at,
        destroyed_at: record.destroyed_at,
        created_at: record.created_at,
    }
}

fn parse_scope(raw: Option<String>, trace: &TraceId) -> Result<String, AppError> {
    match raw {
        Some(value) => {
            let code = value.trim().to_owned();
            match code.as_str() {
                "today" | "history" | "all" => Ok(code),
                _ => Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "审批分组不合法（today / history / all）",
                    Some(serde_json::json!({ "field": "scope", "value": code })),
                    trace.clone(),
                )),
            }
        }
        None => Ok("all".to_owned()),
    }
}

fn parse_status(raw: Option<String>, trace: &TraceId) -> Result<Option<ApprovalStatus>, AppError> {
    match raw {
        Some(value) => {
            let code = value.trim().to_owned();
            let status = ApprovalStatus::from_code(&code).ok_or_else(|| {
                AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "审批状态不合法",
                    Some(serde_json::json!({ "field": "status", "value": code })),
                    trace.clone(),
                )
            })?;
            Ok(Some(status))
        }
        None => Ok(None),
    }
}

/// 列出审批记录；读取前服务层会做一次到期销毁兜底检查（docs/09 §3.4）。
#[tauri::command]
pub async fn ai_approval_list(
    state: tauri::State<'_, AppState>,
    query: ListApprovalsQuery,
) -> Result<Vec<ApprovalDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_approval_handles(&state, &trace)?;

    let scope = parse_scope(query.scope, &trace)?;
    let status = parse_status(query.status, &trace)?;
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let list_query = ApprovalListQuery {
        scope,
        status,
        operation_type: query.operation_type,
        task_id: query.task_id,
        today_date: current_local_date(),
        limit,
    };

    let records = handles.approval.list(&list_query, &trace).await?;
    Ok(records.into_iter().map(approval_dto).collect())
}

/// 按 id 读取审批详情。
#[tauri::command]
pub async fn ai_approval_get(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<ApprovalDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_approval_handles(&state, &trace)?;
    let record = handles.approval.get(&id, &trace).await?;
    Ok(approval_dto(record))
}

/// 审批决策：通过 / 拒绝 / 要求修改（docs/09 §5.2）。
#[tauri::command]
pub async fn ai_approval_decide(
    state: tauri::State<'_, AppState>,
    payload: DecideApprovalPayload,
) -> Result<ApprovalDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_approval_handles(&state, &trace)?;

    let decision = match payload.decision.trim() {
        "approve" => ApprovalDecision::Approve {
            approver_id: payload.approver_id,
            comment: payload.comment,
        },
        "reject" => ApprovalDecision::Reject {
            comment: payload.comment.unwrap_or_default(),
        },
        "request_change" => ApprovalDecision::RequestChange {
            comment: payload.comment.unwrap_or_default(),
        },
        other => {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "审批决策不合法（approve / reject / request_change）",
                Some(serde_json::json!({ "field": "decision", "value": other })),
                trace.clone(),
            ));
        }
    };

    let record = handles
        .approval
        .decide(&payload.id, decision, &trace)
        .await?;
    Ok(approval_dto(record))
}

/// 取消审批：任务取消 / 发起者撤回 / 关联任务进入终态未执行（docs/09 §5.4）。
#[tauri::command]
pub async fn ai_approval_cancel(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<ApprovalDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_approval_handles(&state, &trace)?;
    let record = handles.approval.cancel(&id, &trace).await?;
    Ok(approval_dto(record))
}
