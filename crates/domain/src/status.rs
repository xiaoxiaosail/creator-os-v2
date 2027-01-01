//! AI / MCP / Skills / 工作流域基础状态机。
//!
//! 口径：docs/04 V1.2.5（任务 / 运行 / 步骤 / 产出物 / 审批 / 工作流状态枚举）、
//! docs/07 §9.2 状态流转、docs/09 §4.2 审批状态、docs/10 §5.1–5.2 工作流运行与步骤状态、
//! docs/12 §5.4 验收结果与任务状态。
//!
//! 状态枚举与转移表集中在此；非法转移只复用 shared 错误码全集，不擅自新增错误码。

use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

macro_rules! status_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $($variant:ident = $code:literal),+ $(,)? }
        invalid = $invalid:ident;
        transitions = { $($from:ident: [$($to:ident),*]),* $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            /// 全部合法取值。
            pub const ALL: &'static [Self] = &[$($name::$variant),+];

            /// 序列化为稳定字符串代码（snake_case）。
            pub fn as_str(&self) -> &'static str {
                match self {
                    $($name::$variant => $code),+
                }
            }

            /// 从字符串代码解析；未知值返回 `None`。
            pub fn from_code(value: &str) -> Option<Self> {
                match value {
                    $($code => Some($name::$variant),)+
                    _ => None,
                }
            }

            /// 当前状态允许转移到的目标状态。
            fn allowed_targets(&self) -> &'static [Self] {
                match self {
                    $(Self::$from => &[$($name::$to),*],)*
                }
            }

            /// 是否允许 `self -> next` 转移。
            pub fn can_transition(&self, next: Self) -> bool {
                self.allowed_targets().contains(&next)
            }

            /// 校验状态转移；非法转移返回对应错误码的 `AppError` 信封。
            pub fn transition(&self, next: Self) -> Result<(), AppError> {
                if self.can_transition(next) {
                    Ok(())
                } else {
                    Err(AppError::new(
                        ErrorCode::$invalid,
                        format!("invalid status transition: {} -> {}", self.as_str(), next.as_str()),
                        None,
                        TraceId::generate(),
                    ))
                }
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }
    };
}

status_enum! {
    /// AI 任务主状态（docs/04 V1.2.5 `ai_tasks.task_status`）。
    AiTaskStatus {
        PendingSubmit = "pending_submit",
        Submitted = "submitted",
        Running = "running",
        WaitingInput = "waiting_input",
        PendingReview = "pending_review",
        Accepted = "accepted",
        Rejected = "rejected",
        Failed = "failed",
        Cancelled = "cancelled",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        PendingSubmit: [Submitted],
        Submitted: [Running, Cancelled],
        Running: [WaitingInput, PendingReview, Failed, Cancelled],
        WaitingInput: [Running, Cancelled],
        PendingReview: [Accepted, Rejected],
        Accepted: [],
        Rejected: [],
        Failed: [],
        Cancelled: [],
    }
}

status_enum! {
    /// AI 任务执行记录状态（docs/04 V1.2.5 `ai_task_runs.execution_status`）。
    AiTaskRunStatus {
        Pending = "pending",
        Running = "running",
        WaitingInput = "waiting_input",
        Succeeded = "succeeded",
        Failed = "failed",
        Cancelled = "cancelled",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Pending: [Running, Cancelled],
        Running: [WaitingInput, Succeeded, Failed, Cancelled],
        WaitingInput: [Running, Cancelled],
        Succeeded: [],
        Failed: [],
        Cancelled: [],
    }
}

status_enum! {
    /// AI 任务步骤状态（docs/04 V1.2.5 `ai_task_steps.step_status`）。
    AiTaskStepStatus {
        Pending = "pending",
        Running = "running",
        Succeeded = "succeeded",
        Failed = "failed",
        Skipped = "skipped",
        Cancelled = "cancelled",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Pending: [Running, Skipped, Cancelled],
        Running: [Succeeded, Failed, Cancelled],
        Succeeded: [],
        Failed: [],
        Skipped: [],
        Cancelled: [],
    }
}

status_enum! {
    /// 产出物审核状态（docs/12 §5、docs/04 V1.2.5 `ai_task_artifacts.review_status`）。
    ArtifactReviewStatus {
        Pending = "pending",
        Accepted = "accepted",
        PartialAccepted = "partial_accepted",
        Rejected = "rejected",
    }
    invalid = INVALID_STATE;
    transitions = {
        Pending: [Accepted, PartialAccepted, Rejected],
        Accepted: [],
        PartialAccepted: [],
        Rejected: [],
    }
}

status_enum! {
    /// 产出物审核结论状态（docs/04 V1.2.5 `ai_task_approvals.approval_status`）。
    TaskApprovalStatus {
        Pending = "pending",
        Accepted = "accepted",
        PartialAccepted = "partial_accepted",
        Rejected = "rejected",
    }
    invalid = INVALID_STATE;
    transitions = {
        Pending: [Accepted, PartialAccepted, Rejected],
        Accepted: [],
        PartialAccepted: [],
        Rejected: [],
    }
}

status_enum! {
    /// 执行前审批状态（docs/09 §4.2、docs/04 V1.2.5 `ai_approvals.approval_status`）。
    ApprovalStatus {
        Pending = "pending",
        Approved = "approved",
        Rejected = "rejected",
        Expired = "expired",
        Cancelled = "cancelled",
        Destroyed = "destroyed",
    }
    invalid = INVALID_STATE;
    transitions = {
        Pending: [Approved, Rejected, Expired, Cancelled, Destroyed],
        Approved: [Expired, Cancelled],
        Rejected: [],
        Expired: [],
        Cancelled: [],
        Destroyed: [],
    }
}

status_enum! {
    /// 工作流定义状态（docs/10 §2.3、docs/04 V1.2.5 `workflow_definitions.status`）。
    WorkflowDefinitionStatus {
        Draft = "draft",
        Enabled = "enabled",
        Disabled = "disabled",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Draft: [Enabled, Disabled],
        Enabled: [Disabled],
        Disabled: [Enabled],
    }
}

status_enum! {
    /// 工作流运行状态（docs/10 §5.1、docs/04 V1.2.5 `workflow_runs.execution_status`）。
    WorkflowRunStatus {
        Pending = "pending",
        Running = "running",
        WaitingInput = "waiting_input",
        WaitingApproval = "waiting_approval",
        Succeeded = "succeeded",
        Failed = "failed",
        Cancelled = "cancelled",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Pending: [Running, Cancelled],
        Running: [WaitingInput, WaitingApproval, Succeeded, Failed, Cancelled],
        WaitingInput: [Running, Failed, Cancelled],
        WaitingApproval: [Running, Failed, Cancelled],
        Succeeded: [],
        Failed: [],
        Cancelled: [],
    }
}

status_enum! {
    /// 工作流步骤运行状态（docs/10 §5.2、docs/04 V1.2.5 `workflow_step_runs.step_status`）。
    WorkflowStepStatus {
        Pending = "pending",
        Running = "running",
        WaitingInput = "waiting_input",
        WaitingApproval = "waiting_approval",
        Succeeded = "succeeded",
        Failed = "failed",
        Skipped = "skipped",
        Cancelled = "cancelled",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Pending: [Running, WaitingInput, WaitingApproval, Skipped, Cancelled],
        Running: [WaitingInput, WaitingApproval, Succeeded, Failed, Cancelled],
        WaitingInput: [Running, Failed, Cancelled],
        WaitingApproval: [Running, Failed, Cancelled],
        Succeeded: [],
        Failed: [],
        Skipped: [],
        Cancelled: [],
    }
}

status_enum! {
    /// Skill 生命周期状态（docs/11 §2.3、docs/04 V1.2.5 `skills.status`）。
    ///
    /// `draft` 提交启用为 `enabled`；`enabled` 可停用为 `disabled`；`disabled` 可重新启用；
    /// 任一非归档状态可归档为 `archived`（终态，仅可查看）。
    SkillStatus {
        Draft = "draft",
        Enabled = "enabled",
        Disabled = "disabled",
        Archived = "archived",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Draft: [Enabled, Archived],
        Enabled: [Disabled, Archived],
        Disabled: [Enabled, Archived],
        Archived: [],
    }
}

status_enum! {
    /// 后台任务状态（docs/10 §6.1、docs/04 V1.2.8 `background_jobs.job_status`）。
    ///
    /// `pending` 对应文档中的 queued；`retry_scheduled` 表示退避等待中，
    /// 到期后由 Worker 重新领取。`succeeded` / `cancelled` 为终态；
    /// `failed` 仅在未达 `max_attempts` 时允许回到 `pending` / `retry_scheduled` 重试。
    BackgroundJobStatus {
        Pending = "pending",
        Running = "running",
        Succeeded = "succeeded",
        Failed = "failed",
        Cancelled = "cancelled",
        RetryScheduled = "retry_scheduled",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Pending: [Running, Cancelled, RetryScheduled],
        Running: [Succeeded, Failed, Cancelled],
        Failed: [Pending, RetryScheduled],
        RetryScheduled: [Running, Cancelled],
        Succeeded: [],
        Cancelled: [],
    }
}

status_enum! {
    /// Outbox 事件派发状态（docs/04 V1.2.8 `outbox_events.event_status`）。
    OutboxEventStatus {
        Pending = "pending",
        Published = "published",
        Failed = "failed",
    }
    invalid = WORKFLOW_STATE_INVALID;
    transitions = {
        Pending: [Published, Failed],
        Failed: [Pending],
        Published: [],
    }
}

status_enum! {
    /// 幂等键操作状态（docs/04 V1.2.8 `idempotency_keys.operation_status`）。
    IdempotencyStatus {
        InProgress = "in_progress",
        Completed = "completed",
        Conflict = "conflict",
        Failed = "failed",
    }
    invalid = INVALID_STATE;
    transitions = {
        InProgress: [Completed, Failed, Conflict],
        Completed: [],
        Conflict: [],
        Failed: [InProgress],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_status_roundtrips_code() {
        for status in AiTaskStatus::ALL {
            let parsed = AiTaskStatus::from_code(status.as_str()).expect("roundtrip");
            assert_eq!(parsed, *status);
        }
        assert!(AiTaskStatus::from_code("not_a_status").is_none());
    }

    #[test]
    fn legal_task_transitions_are_accepted() {
        assert!(AiTaskStatus::PendingSubmit.can_transition(AiTaskStatus::Submitted));
        assert!(AiTaskStatus::Running.can_transition(AiTaskStatus::PendingReview));
        assert!(AiTaskStatus::PendingReview.can_transition(AiTaskStatus::Accepted));
        assert!(AiTaskStatus::WaitingInput.can_transition(AiTaskStatus::Running));
    }

    #[test]
    fn illegal_task_transitions_are_rejected_with_error_code() {
        let err = AiTaskStatus::Accepted
            .transition(AiTaskStatus::Running)
            .expect_err("terminal state cannot transition");
        assert_eq!(err.code, ErrorCode::WORKFLOW_STATE_INVALID.code);
        assert!(!err.trace_id.is_empty());

        let err = ArtifactReviewStatus::Rejected
            .transition(ArtifactReviewStatus::Accepted)
            .expect_err("rejected artifact cannot reopen");
        assert_eq!(err.code, ErrorCode::INVALID_STATE.code);
    }

    #[test]
    fn approval_state_machine_follows_ai_approval_spec() {
        assert!(ApprovalStatus::Pending.can_transition(ApprovalStatus::Approved));
        assert!(ApprovalStatus::Approved.can_transition(ApprovalStatus::Expired));
        assert!(!ApprovalStatus::Destroyed.can_transition(ApprovalStatus::Pending));
        let err = ApprovalStatus::Rejected
            .transition(ApprovalStatus::Approved)
            .expect_err("rejected approval cannot approve");
        assert_eq!(err.code, ErrorCode::INVALID_STATE.code);
    }

    #[test]
    fn workflow_run_and_step_state_machines_are_consistent() {
        assert!(WorkflowRunStatus::Running.can_transition(WorkflowRunStatus::WaitingApproval));
        assert!(WorkflowRunStatus::WaitingApproval.can_transition(WorkflowRunStatus::Running));
        assert!(WorkflowStepStatus::Pending.can_transition(WorkflowStepStatus::WaitingInput));
        assert!(WorkflowStepStatus::Succeeded
            .transition(WorkflowStepStatus::Running)
            .is_err());
    }

    #[test]
    fn skill_status_roundtrips_code() {
        for status in SkillStatus::ALL {
            let parsed = SkillStatus::from_code(status.as_str()).expect("roundtrip");
            assert_eq!(parsed, *status);
        }
    }

    #[test]
    fn background_job_state_machine_follows_scheduler_spec() {
        assert!(BackgroundJobStatus::Pending.can_transition(BackgroundJobStatus::Running));
        assert!(BackgroundJobStatus::Running.can_transition(BackgroundJobStatus::Succeeded));
        assert!(BackgroundJobStatus::Failed.can_transition(BackgroundJobStatus::RetryScheduled));
        assert!(BackgroundJobStatus::RetryScheduled.can_transition(BackgroundJobStatus::Running));
        assert!(!BackgroundJobStatus::Succeeded.can_transition(BackgroundJobStatus::Pending));
        assert!(BackgroundJobStatus::Cancelled
            .transition(BackgroundJobStatus::Pending)
            .is_err());
    }

    #[test]
    fn outbox_and_idempotency_state_machines_are_consistent() {
        assert!(OutboxEventStatus::Pending.can_transition(OutboxEventStatus::Published));
        assert!(OutboxEventStatus::Failed.can_transition(OutboxEventStatus::Pending));
        assert!(!OutboxEventStatus::Published.can_transition(OutboxEventStatus::Pending));
        assert!(IdempotencyStatus::InProgress.can_transition(IdempotencyStatus::Completed));
        assert!(IdempotencyStatus::Completed
            .transition(IdempotencyStatus::InProgress)
            .is_err());
    }
}
