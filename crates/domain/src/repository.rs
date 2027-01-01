//! 持久化端口（端口在领域层，适配器在 infra-sqlite）。
//!
//! 本卡（W3-01）只落地 AI 任务 / 执行前审批 / 工作流运行三个核心聚合的基础读写端口，
//! 完整用例服务与其余表的仓储由后续 W3 任务卡补齐。
//!
//! 口径：docs/04 V1.2.5、docs/09 §3.1、docs/10 §2.1；错误统一走 shared `AppError` 信封。

use std::future::Future;

use shared::error::AppError;

use crate::status::{AiTaskStatus, ApprovalStatus, WorkflowRunStatus};

/// 新建 AI 任务命令。
#[derive(Debug, Clone)]
pub struct NewAiTask {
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
    pub status: AiTaskStatus,
    pub priority: i32,
    pub input_summary: Option<String>,
    pub input_reference: Option<String>,
    pub created_by: Option<String>,
}

/// AI 任务持久化记录。
#[derive(Debug, Clone)]
pub struct AiTaskRecord {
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
    pub status: AiTaskStatus,
    pub priority: i32,
    pub input_summary: Option<String>,
    pub input_reference: Option<String>,
    pub created_by: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// AI 任务仓储端口。
pub trait AiTaskRepository {
    /// 插入一条 AI 任务并返回落库记录。
    fn create(&self, new: NewAiTask)
        -> impl Future<Output = Result<AiTaskRecord, AppError>> + Send;

    /// 按 ID 查询任务；不存在返回 `Ok(None)`。
    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRecord>, AppError>> + Send;

    /// 更新任务状态（调用方须先通过状态机校验合法转移）。
    fn update_status(
        &self,
        id: &str,
        status: AiTaskStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// 新建执行前审批命令。
#[derive(Debug, Clone)]
pub struct NewAiApproval {
    pub id: String,
    pub task_id: String,
    pub task_run_id: Option<String>,
    pub operation_type: String,
    pub target_object_type: String,
    pub target_object_id: Option<String>,
    pub proposed_change_reference: Option<String>,
    pub status: ApprovalStatus,
    pub approver_id: Option<String>,
    pub approval_comment: Option<String>,
    pub approval_date: String,
}

/// 执行前审批持久化记录。
#[derive(Debug, Clone)]
pub struct AiApprovalRecord {
    pub id: String,
    pub task_id: String,
    pub task_run_id: Option<String>,
    pub operation_type: String,
    pub target_object_type: String,
    pub target_object_id: Option<String>,
    pub proposed_change_reference: Option<String>,
    pub status: ApprovalStatus,
    pub approver_id: Option<String>,
    pub approval_comment: Option<String>,
    pub approval_date: String,
    pub reviewed_at: Option<String>,
    pub approved_at: Option<String>,
    pub destroyed_at: Option<String>,
    pub created_at: String,
}

/// 执行前审批仓储端口。
pub trait AiApprovalRepository {
    /// 插入一条审批记录并返回落库记录。
    fn create(
        &self,
        new: NewAiApproval,
    ) -> impl Future<Output = Result<AiApprovalRecord, AppError>> + Send;

    /// 按 ID 查询审批记录；不存在返回 `Ok(None)`。
    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<AiApprovalRecord>, AppError>> + Send;
}

/// 新建工作流运行实例命令。
#[derive(Debug, Clone)]
pub struct NewWorkflowRun {
    pub id: String,
    pub workflow_definition_id: String,
    pub related_project_id: Option<String>,
    pub status: WorkflowRunStatus,
    pub current_step: Option<String>,
    pub execution_context_json: Option<String>,
}

/// 工作流运行实例持久化记录。
#[derive(Debug, Clone)]
pub struct WorkflowRunRecord {
    pub id: String,
    pub workflow_definition_id: String,
    pub related_project_id: Option<String>,
    pub status: WorkflowRunStatus,
    pub current_step: Option<String>,
    pub execution_context_json: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
}

/// 工作流运行仓储端口。
pub trait WorkflowRunRepository {
    /// 插入一条工作流运行实例并返回落库记录。
    fn create(
        &self,
        new: NewWorkflowRun,
    ) -> impl Future<Output = Result<WorkflowRunRecord, AppError>> + Send;

    /// 按 ID 查询运行实例；不存在返回 `Ok(None)`。
    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<WorkflowRunRecord>, AppError>> + Send;
}
