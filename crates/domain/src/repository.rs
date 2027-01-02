//! 持久化端口（端口在领域层，适配器在 infra-sqlite）。
//!
//! W3-01 落地 AI 任务 / 执行前审批 / 工作流运行三个核心聚合的基础读写端口；
//! W3-04 补齐执行前审批的列表筛选、状态条件转移、到期销毁与审计端口。
//!
//! 口径：docs/04 V1.2.5、docs/09 §3.1/§3.3–3.4/§4.2、docs/10 §2.1；错误统一走 shared `AppError` 信封。

use std::future::Future;

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};

use crate::status::{
    AiTaskRunStatus, AiTaskStatus, ApprovalStatus, ArtifactReviewStatus, BackgroundJobStatus,
    IdempotencyStatus, OutboxEventStatus, SkillStatus, TaskApprovalStatus,
    WorkflowDefinitionStatus, WorkflowRunStatus,
};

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
#[derive(Debug, Clone, Serialize)]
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

/// AI 任务列表过滤条件（面板查询；可见性裁剪由仓储 `*_visible` 方法负责）。
#[derive(Debug, Clone, Default)]
pub struct AiTaskListFilter {
    pub task_status: Option<AiTaskStatus>,
    pub task_type: Option<String>,
    pub related_project_id: Option<String>,
}

/// 新建 AI 任务执行记录命令（一次领取 / 一次重试对应一条 run）。
#[derive(Debug, Clone)]
pub struct NewAiTaskRun {
    pub id: String,
    pub ai_task_id: String,
    pub run_number: i32,
    pub connection_snapshot_json: Option<String>,
    pub input_snapshot_json: Option<String>,
    pub execution_status: AiTaskRunStatus,
    pub idempotency_key: Option<String>,
    pub started_at: Option<String>,
}

/// AI 任务执行记录持久化记录。
#[derive(Debug, Clone, Serialize)]
pub struct AiTaskRunRecord {
    pub id: String,
    pub ai_task_id: String,
    pub run_number: i32,
    pub connection_snapshot_json: Option<String>,
    pub input_snapshot_json: Option<String>,
    pub output_snapshot_json: Option<String>,
    pub execution_status: AiTaskRunStatus,
    pub idempotency_key: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub created_at: String,
}

/// 新建 AI 任务产出物命令。
#[derive(Debug, Clone)]
pub struct NewAiTaskArtifact {
    pub id: String,
    pub ai_task_run_id: String,
    pub artifact_type: String,
    pub artifact_reference: String,
    pub artifact_version: Option<String>,
    pub target_object_type: Option<String>,
    pub target_object_id: Option<String>,
    pub review_status: ArtifactReviewStatus,
}

/// AI 任务产出物持久化记录。
#[derive(Debug, Clone, Serialize)]
pub struct AiTaskArtifactRecord {
    pub id: String,
    pub ai_task_run_id: String,
    pub artifact_type: String,
    pub artifact_reference: String,
    pub artifact_version: Option<String>,
    pub target_object_type: Option<String>,
    pub target_object_id: Option<String>,
    pub review_status: ArtifactReviewStatus,
    pub created_at: String,
}

/// 新建产出物审核结论命令（docs/12 §5；docs/04 V1.2.5 `ai_task_approvals`）。
#[derive(Debug, Clone)]
pub struct NewTaskApproval {
    pub id: String,
    pub ai_task_run_id: String,
    pub reviewer_id: Option<String>,
    pub approval_status: TaskApprovalStatus,
    pub review_comment: Option<String>,
    pub reviewed_at: String,
}

/// 产出物审核结论持久化记录。
#[derive(Debug, Clone, Serialize)]
pub struct TaskApprovalRecord {
    pub id: String,
    pub ai_task_run_id: String,
    pub reviewer_id: Option<String>,
    pub approval_status: TaskApprovalStatus,
    pub review_comment: Option<String>,
    pub reviewed_at: Option<String>,
    pub created_at: String,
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

    /// 更新任务终态状态与完成时间（调用方须先通过状态机校验合法转移）。
    fn update_task_completed(
        &self,
        id: &str,
        status: AiTaskStatus,
        completed_at: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 面板分页查询任务（不做 MCP 客户端可见性裁剪）。
    fn list(
        &self,
        filter: &AiTaskListFilter,
        page: &ValidatedPage,
    ) -> impl Future<Output = Result<PageResult<AiTaskRecord>, AppError>> + Send;

    /// MCP 客户端可见任务分页：`external_mcp` 通道；未领取的 `submitted` 任务，
    /// 或已分配给当前客户端的任务；`pending_submit` 与直接 API 任务不返回。
    fn list_visible(
        &self,
        client_id: &str,
        filter: &AiTaskListFilter,
        page: &ValidatedPage,
    ) -> impl Future<Output = Result<PageResult<AiTaskRecord>, AppError>> + Send;

    /// 按 ID 查询当前客户端可见的任务；不可见或不存在返回 `Ok(None)`。
    fn find_visible(
        &self,
        id: &str,
        client_id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRecord>, AppError>> + Send;

    /// 原子领取任务：仅 `submitted` 且（未分配或已分配给当前客户端）可被领取；
    /// 写入客户端 ID、开始时间并置 `running`；返回受影响行数（0 表示已被他人领取）。
    fn claim(
        &self,
        id: &str,
        client_id: &str,
        now: &str,
    ) -> impl Future<Output = Result<u32, AppError>> + Send;

    /// 下一执行记录序号（从 1 递增）。
    fn next_run_number(
        &self,
        ai_task_id: &str,
    ) -> impl Future<Output = Result<i32, AppError>> + Send;

    /// 插入一条执行记录并返回落库记录。
    fn create_run(
        &self,
        new: NewAiTaskRun,
    ) -> impl Future<Output = Result<AiTaskRunRecord, AppError>> + Send;

    /// 按 ID 查询执行记录；不存在返回 `Ok(None)`。
    fn find_run(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRunRecord>, AppError>> + Send;

    /// 按任务 + 幂等键查询执行记录（同键重放复用既有 run）。
    fn find_run_by_idempotency(
        &self,
        ai_task_id: &str,
        idempotency_key: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRunRecord>, AppError>> + Send;

    /// 更新执行记录状态、错误信息与输出快照；完成时间按状态写入。
    fn update_run(
        &self,
        id: &str,
        status: AiTaskRunStatus,
        error_code: Option<&str>,
        error_message: Option<&str>,
        output_snapshot_json: Option<&str>,
        completed_at: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 查询任务最新一条执行记录；不存在返回 `Ok(None)`。
    fn latest_run(
        &self,
        ai_task_id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskRunRecord>, AppError>> + Send;

    /// 插入一条产出物并返回落库记录。
    fn create_artifact(
        &self,
        new: NewAiTaskArtifact,
    ) -> impl Future<Output = Result<AiTaskArtifactRecord, AppError>> + Send;

    /// 按执行记录查询产出物，最新在前。
    fn list_artifacts(
        &self,
        ai_task_run_id: &str,
    ) -> impl Future<Output = Result<Vec<AiTaskArtifactRecord>, AppError>> + Send;

    /// 按 ID 查询产出物；不存在返回 `Ok(None)`。
    fn find_artifact(
        &self,
        artifact_id: &str,
    ) -> impl Future<Output = Result<Option<AiTaskArtifactRecord>, AppError>> + Send;

    /// 写入一条产出物审核结论并返回落库记录。
    fn create_task_approval(
        &self,
        new: NewTaskApproval,
    ) -> impl Future<Output = Result<TaskApprovalRecord, AppError>> + Send;

    /// 按执行记录查询最新一条审核结论；不存在返回 `Ok(None)`。
    fn latest_task_approval(
        &self,
        ai_task_run_id: &str,
    ) -> impl Future<Output = Result<Option<TaskApprovalRecord>, AppError>> + Send;

    /// 更新产出物审核状态；返回受影响行数（0 表示产出物不存在）。
    fn update_artifact_review(
        &self,
        artifact_id: &str,
        status: ArtifactReviewStatus,
    ) -> impl Future<Output = Result<u32, AppError>> + Send;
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

/// 执行前审批列表查询（docs/09 §3.3 今日/历史分组、§7.1 筛选条件）。
#[derive(Debug, Clone)]
pub struct ApprovalListQuery {
    /// 分组：`today`（`approval_date` = 本地今日）/ `history`（早于今日）/ `all`（不分组）。
    pub scope: String,
    /// 按审批状态筛选；空为不限。
    pub status: Option<ApprovalStatus>,
    /// 按操作类型筛选；空为不限。
    pub operation_type: Option<String>,
    /// 按关联任务筛选；空为不限。
    pub task_id: Option<String>,
    /// 当前本地日历日（`YYYY-MM-DD`，默认 Asia/Shanghai 口径），today/history 分组依据。
    pub today_date: String,
    /// 回传条数上限，由调用方约束。
    pub limit: u32,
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

    /// 按条件列表审批记录，最新在前（docs/09 §3.3、§7.1）。
    fn list(
        &self,
        query: &ApprovalListQuery,
    ) -> impl Future<Output = Result<Vec<AiApprovalRecord>, AppError>> + Send;

    /// 条件转移为 `approved`：仅 `pending` 命中；写审批人、意见、`reviewed_at`、`approved_at`。
    /// 返回 `false` 表示记录不存在或状态已变化（并发 / 终态不可重开）。
    fn mark_approved(
        &self,
        id: &str,
        approver_id: &str,
        comment: Option<&str>,
        reviewed_at: &str,
        approved_at: &str,
    ) -> impl Future<Output = Result<bool, AppError>> + Send;

    /// 条件转移为 `rejected`：仅 `pending` 命中；写意见与 `reviewed_at`。
    /// 返回 `false` 表示记录不存在或状态已变化。
    fn mark_rejected(
        &self,
        id: &str,
        comment: &str,
        reviewed_at: &str,
    ) -> impl Future<Output = Result<bool, AppError>> + Send;

    /// 条件转移为 `cancelled`：`pending` / `approved` 命中（任务取消或撤回）。
    /// 返回 `false` 表示记录不存在或已进入终态。
    fn mark_cancelled(&self, id: &str) -> impl Future<Output = Result<bool, AppError>> + Send;

    /// 条件转移为 `expired`：`pending` / `approved` 命中（内容哈希或目标版本变化）。
    /// 返回 `false` 表示记录不存在或已进入终态。
    fn mark_expired(&self, id: &str) -> impl Future<Output = Result<bool, AppError>> + Send;

    /// 自动销毁：仅 `pending` 且 `reviewed_at IS NULL` 命中；清空拟变更引用与审批意见，
    /// 写 `destroyed_at`，仅留最小元数据（docs/09 §3.4）。返回 `false` 表示不满足销毁条件。
    fn destroy(
        &self,
        id: &str,
        destroyed_at: &str,
    ) -> impl Future<Output = Result<bool, AppError>> + Send;

    /// 列出到期应销毁的历史待审记录：`pending` 且从未审核，`approval_date + 8 天 00:00`
    /// 已到达（docs/09 §3.4：12/1 创建，12/9 00:00 销毁）。
    fn list_due_destruction(
        &self,
        today_date: &str,
    ) -> impl Future<Output = Result<Vec<AiApprovalRecord>, AppError>> + Send;
}

/// 执行前审批域审计写入端口（docs/09 §7.3：创建/通过/拒绝/失效/取消/销毁全部留痕）。
pub trait ApprovalAuditPort {
    /// 追加写一条审计记录；实现方负责快照脱敏。
    fn record(&self, entry: AuditEntry) -> impl Future<Output = Result<(), AppError>> + Send;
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

    /// 按项目（可空）列运行实例，最新在前；`limit` 上限由调用方约束。
    fn list_runs(
        &self,
        related_project_id: Option<&str>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<WorkflowRunRecord>, AppError>> + Send;

    /// 更新运行状态（调用方须先通过状态机校验合法转移）。
    fn update_status(
        &self,
        id: &str,
        status: WorkflowRunStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 更新当前步骤标记（仅展示与恢复用；完整状态以步骤运行为准）。
    fn update_current_step(
        &self,
        id: &str,
        current_step: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send;
}

// ---------------------------------------------------------------------------
// W3-08：后台任务 / Outbox / 幂等键 / 工作流定义端口。
// 口径：docs/10 §2.1、§5、§6、§7；docs/04 V1.2.8、V1.2.10、V1.2.13。
// ---------------------------------------------------------------------------

/// 新建后台任务命令。
#[derive(Debug, Clone)]
pub struct NewBackgroundJob {
    pub id: String,
    /// 任务编码（对应工作流步骤 / 业务动作，如 `asset_import.scan`）。
    pub job_code: String,
    /// 队列名：`default` / `ai` / `import` / `backup` / `index`（docs/10 §6.3）。
    pub queue_name: String,
    pub idempotency_key: Option<String>,
    pub max_attempts: i32,
    pub input_json: Option<String>,
}

/// 后台任务持久化记录。
#[derive(Debug, Clone)]
pub struct BackgroundJobRecord {
    pub id: String,
    pub job_code: String,
    pub queue_name: String,
    pub idempotency_key: Option<String>,
    pub status: BackgroundJobStatus,
    pub progress: i32,
    pub input_json: Option<String>,
    pub result_json: Option<String>,
    pub error_message: Option<String>,
    pub error_code: Option<String>,
    pub attempt_count: i32,
    pub max_attempts: i32,
    pub next_retry_at: Option<String>,
    pub locked_at: Option<String>,
    pub locked_by: Option<String>,
    pub heartbeat_at: Option<String>,
    pub cancel_requested_at: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
}

/// 后台任务仓储端口（docs/10 §6.1–6.3、docs/06 §9.2）。
///
/// 领取必须是单条原子条件更新，保证多 Worker 并发下唯一领取；租约超时后
/// 任务可被其他 Worker 重新领取，副作用由幂等键兜底。
pub trait BackgroundJobRepository {
    /// 插入一条后台任务（初始 `pending`）并返回落库记录。
    fn create(
        &self,
        new: NewBackgroundJob,
    ) -> impl Future<Output = Result<BackgroundJobRecord, AppError>> + Send;

    /// 按 ID 查询任务；不存在返回 `Ok(None)`。
    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<BackgroundJobRecord>, AppError>> + Send;

    /// 原子领取一条到期任务：置 `running`，写 `locked_by / locked_at / heartbeat_at`，
    /// `attempt_count` 加一；无到期任务返回 `Ok(None)`。
    ///
    /// 到期条件：状态为 `pending` / `retry_scheduled`，且 `next_retry_at` 为空或
    /// 不晚于 `now`；未请求取消。`queue` 为空时不限队列。
    fn claim_next(
        &self,
        queue: Option<&str>,
        worker_id: &str,
        now: &str,
    ) -> impl Future<Output = Result<Option<BackgroundJobRecord>, AppError>> + Send;

    /// 刷新租约心跳（仅持有该锁的 Worker 可续期）。
    fn heartbeat(
        &self,
        id: &str,
        worker_id: &str,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 标记成功：写结果、进度与完成时间，置 `succeeded`。
    fn mark_succeeded(
        &self,
        id: &str,
        result_json: Option<&str>,
        progress: i32,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 标记失败：`retryable = false`（业务校验、配置缺失等不可重试错误）直接落
    /// `failed` 终态、清锁、不写 `next_retry_at`，不受剩余 attempt 数影响；
    /// `retryable = true` 且未达 `max_attempts` 时按 `retry_after_ms` 进入
    /// `retry_scheduled`（退避时间为空则回到 `pending`），达上限置 `failed` 终态。
    fn mark_failed(
        &self,
        id: &str,
        error_code: &str,
        error_message: &str,
        retryable: bool,
        retry_after_ms: Option<i64>,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 请求取消：写 `cancel_requested_at`；Worker 在步骤边界检查后进入 `cancelled`。
    fn request_cancel(
        &self,
        id: &str,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 标记任务为已取消：Worker 在步骤边界检查到取消请求时落终态。
    fn mark_cancelled(
        &self,
        id: &str,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 崩溃恢复：把心跳超时的 `running` 任务重新入队（清锁、清退避时间），
    /// 返回被回收的任务列表。
    fn recover_expired(
        &self,
        worker_id: &str,
        lease_timeout_ms: i64,
        now: &str,
    ) -> impl Future<Output = Result<Vec<BackgroundJobRecord>, AppError>> + Send;

    /// 列出任务（可按队列过滤），最新在前。
    fn list(
        &self,
        queue: Option<&str>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<BackgroundJobRecord>, AppError>> + Send;

    /// 手动重试：仅 `failed` 任务可重新入队；终态 `succeeded` / `cancelled` 返回
    /// `JOB_NOT_RETRYABLE`。
    fn retry(
        &self,
        id: &str,
        now: &str,
    ) -> impl Future<Output = Result<BackgroundJobRecord, AppError>> + Send;
}

/// 新建 Outbox 事件命令（由 `EventEnvelope` 映射）。
#[derive(Debug, Clone)]
pub struct NewOutboxEvent {
    pub id: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub event_type: String,
    pub event_version: i32,
    pub payload_json: String,
}

/// Outbox 事件持久化记录。
#[derive(Debug, Clone)]
pub struct OutboxEventRecord {
    pub id: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub event_type: String,
    pub event_version: i32,
    pub payload_json: String,
    pub status: OutboxEventStatus,
    pub created_at: String,
    pub published_at: Option<String>,
    pub attempt_count: i32,
    pub last_error: Option<String>,
}

/// Outbox 仓储端口（docs/10 §7.1–7.2、docs/04 V1.2.13）。
pub trait OutboxRepository {
    /// 写入一条待派发事件（与业务写入同事务由应用层编排）。
    fn create(
        &self,
        new: NewOutboxEvent,
    ) -> impl Future<Output = Result<OutboxEventRecord, AppError>> + Send;

    /// 领取待派发事件（P0 单 Worker 模型；按创建时间升序）。
    fn claim_pending(
        &self,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<OutboxEventRecord>, AppError>> + Send;

    /// 标记已发布。
    fn mark_published(
        &self,
        id: &str,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 记录一次派发失败：`attempt_count` 加一；`retryable = false`（如未注册处理器）
    /// 直接置 `failed` 终态；`retryable = true` 时达 `max_attempts` 置 `failed`，
    /// 否则回到 `pending` 等待下次派发。
    fn mark_failed(
        &self,
        id: &str,
        error: &str,
        retryable: bool,
        now: &str,
        max_attempts: u32,
    ) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// 幂等键持久化记录。
#[derive(Debug, Clone)]
pub struct IdempotencyRecord {
    pub id: String,
    pub scope: String,
    pub idempotency_key: String,
    pub request_hash: String,
    pub response_reference: Option<String>,
    pub operation_status: IdempotencyStatus,
    pub expires_at: Option<String>,
    pub created_at: String,
}

/// 注册结果：新键 / 同哈希重放 / 哈希冲突。
#[derive(Debug, Clone)]
pub enum IdempotencyOutcome {
    Fresh(IdempotencyRecord),
    Replayed(IdempotencyRecord),
    Conflict,
}

/// 幂等键仓储端口（docs/04 V1.2.8、V1.2.10 `UNIQUE(scope, idempotency_key)`）。
pub trait IdempotencyRepository {
    /// 登记幂等键：
    /// - 不存在：插入 `in_progress`，返回 `Fresh`；
    /// - 已存在且 `request_hash` 一致：返回 `Replayed`（不覆盖旧结果）；
    /// - 已存在但 `request_hash` 不同：返回 `Conflict`，不得复用旧结果。
    fn register(
        &self,
        scope: &str,
        key: &str,
        request_hash: &str,
        expires_at: Option<&str>,
    ) -> impl Future<Output = Result<IdempotencyOutcome, AppError>> + Send;

    /// 登记完成结果（`completed` / `failed` / `conflict`）并写响应引用。
    fn complete(
        &self,
        id: &str,
        response_reference: Option<&str>,
        status: IdempotencyStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 按作用域与键查询；不存在返回 `Ok(None)`。
    fn find(
        &self,
        scope: &str,
        key: &str,
    ) -> impl Future<Output = Result<Option<IdempotencyRecord>, AppError>> + Send;
}

/// 待播种的工作流定义（P0 基线 v1.0.0）。
#[derive(Debug, Clone)]
pub struct SeedWorkflowDefinition {
    pub workflow_code: String,
    pub workflow_name: String,
    pub workflow_version: String,
    pub definition_json: String,
}

/// 工作流定义持久化记录。
#[derive(Debug, Clone)]
pub struct WorkflowDefinitionRecord {
    pub id: String,
    pub workflow_code: String,
    pub workflow_name: String,
    pub workflow_version: String,
    pub definition_json: String,
    pub status: WorkflowDefinitionStatus,
    pub created_at: String,
}

/// 工作流定义仓储端口（docs/10 §2.3、§4.1）。
pub trait WorkflowDefinitionRepository {
    /// 列出全部 `enabled` 定义，按编码排序。
    fn list_enabled(
        &self,
    ) -> impl Future<Output = Result<Vec<WorkflowDefinitionRecord>, AppError>> + Send;

    /// 按编码查启用定义；不存在或已停用返回 `Ok(None)`。
    fn find_enabled_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<WorkflowDefinitionRecord>, AppError>> + Send;

    /// 按 `(workflow_code, workflow_version)` 幂等播种缺失的定义；已存在不覆盖。
    fn seed_if_missing(
        &self,
        seeds: &[SeedWorkflowDefinition],
    ) -> impl Future<Output = Result<(), AppError>> + Send;
}

// ---------------------------------------------------------------------------
// W3-07：Skills 域端口。
// 口径：docs/11 §2.1–2.4、docs/04 V1.2.5 `skills` 表；版本更新创建新行，不覆盖历史。
// ---------------------------------------------------------------------------

/// 待播种的内置 Skill（P0 基线 v1.0.0）。
#[derive(Debug, Clone)]
pub struct SeedSkill {
    pub skill_code: String,
    pub skill_name: String,
    pub skill_version: String,
    pub description: String,
    pub applicable_task_types_json: String,
    pub applicable_scope_json: Option<String>,
    pub content: String,
    pub content_hash: String,
    pub input_schema_json: Option<String>,
    pub output_schema_json: Option<String>,
    pub required_resources_json: String,
    pub allowed_tools_json: String,
    pub changelog: Option<String>,
    pub created_by: Option<String>,
}

/// Skill 持久化记录（历史版本只读；docs/11 §2.1）。
#[derive(Debug, Clone, Serialize)]
pub struct SkillRecord {
    pub id: String,
    pub skill_code: String,
    pub skill_name: String,
    pub skill_version: String,
    pub status: SkillStatus,
    pub description: Option<String>,
    pub applicable_task_types_json: Option<String>,
    pub applicable_scope_json: Option<String>,
    pub content: String,
    pub content_hash: String,
    pub input_schema_json: Option<String>,
    pub output_schema_json: Option<String>,
    pub required_resources_json: Option<String>,
    pub allowed_tools_json: Option<String>,
    pub changelog: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// Skill 仓储端口（docs/11 §2.4、§5.1）。
pub trait SkillRepository {
    /// 列出全部 Skill 版本记录（仓储按编码、版本排序返回）。
    fn list(&self) -> impl Future<Output = Result<Vec<SkillRecord>, AppError>> + Send;

    /// 按编码 + 可选版本读取；`version` 为空时返回当前 `enabled` 版本；不存在返回 `Ok(None)`。
    fn find_by_code(
        &self,
        code: &str,
        version: Option<&str>,
    ) -> impl Future<Output = Result<Option<SkillRecord>, AppError>> + Send;

    /// 按编码读取任意状态的最新版本（启停等管理操作用；不存在返回 `Ok(None)`）。
    fn find_any_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<SkillRecord>, AppError>> + Send;

    /// 按 `(skill_code, skill_version)` 幂等播种缺失的内置 Skill；已存在不覆盖。
    fn seed_if_missing(
        &self,
        seeds: &[SeedSkill],
    ) -> impl Future<Output = Result<(), AppError>> + Send;

    /// 更新状态（调用方须先通过状态机校验合法转移）。
    fn update_status(
        &self,
        id: &str,
        status: SkillStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send;
}
