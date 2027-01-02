//! AI 产出物审核与写回（接受 / 部分接受 / 拒绝）（docs/12 §4–7；docs/05 §8.8；docs/09 §1.3）。
//!
//! 本服务只做编排：
//!
//! - 审核结论落 `ai_task_approvals`，联动产出物 `review_status` 与任务终态；
//! - 拒绝 / 部分接受必须填写原因（docs/12 §5.2、§5.3）；
//! - 写回前校验目标对象版本与内容哈希；版本已变化显式返回冲突，不静默覆盖；
//! - 新版本生成经 [`ArtifactWritebackPort`] 委托 W2 内容域应用服务，历史版本不可覆盖。
//!
//! 本层不解析内容域业务规则，不直连数据库 / 运行时；错误口径复用 shared 冻结错误码。

use domain::ai_task::AiTaskAuditPort;
use domain::repository::{
    AiTaskArtifactRecord, AiTaskRecord, AiTaskRepository, AiTaskRunRecord, NewTaskApproval,
    OutboxRepository, TaskApprovalRecord,
};
use domain::status::{AiTaskStatus, ArtifactReviewStatus, TaskApprovalStatus};
use domain::writeback::{
    ArtifactWritebackPort, WritebackOutcome, WritebackPayload, WritebackTarget,
};
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 审核原因最大长度。
const COMMENT_MAX: usize = 500;

/// 审核结论动作入参。
#[derive(Debug, Clone)]
pub struct ReviewDecisionInput {
    pub task_id: String,
    /// 指定执行记录；缺省取任务最新一条成功执行记录。
    pub run_id: Option<String>,
    /// 指定产出物；缺省取执行记录的首条产出物。
    pub artifact_id: Option<String>,
    /// `accepted` / `partial_accepted` / `rejected`。
    pub action: String,
    pub reviewer_id: Option<String>,
    /// 拒绝 / 部分接受必填；接受可空。
    pub comment: Option<String>,
    /// 部分接受时纳入写回的条目范围；全量接受为空。
    pub accepted_items: Vec<String>,
}

/// 审核结论落库结果。
#[derive(Debug, Clone)]
pub struct ReviewDecisionOutcome {
    pub task: AiTaskRecord,
    pub approval: TaskApprovalRecord,
    pub artifact: AiTaskArtifactRecord,
}

/// AI 产出物审核 / 写回用例服务。
pub struct AiReviewService<Tasks, Outbox, Audit, Wb> {
    tasks: Tasks,
    outbox: Outbox,
    audit: Audit,
    writeback: Wb,
}

impl<Tasks, Outbox, Audit, Wb> AiReviewService<Tasks, Outbox, Audit, Wb>
where
    Tasks: AiTaskRepository,
    Outbox: OutboxRepository,
    Audit: AiTaskAuditPort,
    Wb: ArtifactWritebackPort,
{
    pub fn new(tasks: Tasks, outbox: Outbox, audit: Audit, writeback: Wb) -> Self {
        Self {
            tasks,
            outbox,
            audit,
            writeback,
        }
    }

    /// 记录一次人工审核结论（接受 / 部分接受 / 拒绝）。
    ///
    /// 前置条件：任务处于 `pending_review`；执行记录成功；产出物待审核。
    pub async fn decide(
        &self,
        input: ReviewDecisionInput,
        trace: &TraceId,
    ) -> Result<ReviewDecisionOutcome, AppError> {
        let task_id = input.task_id.trim().to_owned();
        let task = self
            .tasks
            .find_by_id(&task_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        if task.status != AiTaskStatus::PendingReview {
            return Err(state_invalid(task.status.as_str(), "pending_review", trace));
        }

        let run = self
            .resolve_run(&task, input.run_id.as_deref(), trace)
            .await?;
        let artifact = self
            .resolve_artifact(&run, input.artifact_id.as_deref(), trace)
            .await?;

        let approval_status = TaskApprovalStatus::from_code(input.action.trim())
            .filter(|s| !matches!(s, TaskApprovalStatus::Pending))
            .ok_or_else(|| validation_failed("action", "审核动作不在允许集合", trace))?;

        let comment = normalize_comment(input.comment, trace)?;
        match approval_status {
            TaskApprovalStatus::Rejected | TaskApprovalStatus::PartialAccepted => {
                if comment.is_none() {
                    return Err(validation_failed(
                        "comment",
                        "拒绝 / 部分接受必须填写原因",
                        trace,
                    ));
                }
            }
            TaskApprovalStatus::Accepted | TaskApprovalStatus::Pending => {}
        }

        let now = current_timestamp_iso();
        let approval = self
            .tasks
            .create_task_approval(NewTaskApproval {
                id: new_uuid(),
                ai_task_run_id: run.id.clone(),
                reviewer_id: input.reviewer_id.clone(),
                approval_status,
                review_comment: comment.clone(),
                reviewed_at: now.clone(),
            })
            .await?;

        let artifact_status = match approval_status {
            TaskApprovalStatus::Accepted => ArtifactReviewStatus::Accepted,
            TaskApprovalStatus::PartialAccepted => ArtifactReviewStatus::PartialAccepted,
            TaskApprovalStatus::Rejected => ArtifactReviewStatus::Rejected,
            TaskApprovalStatus::Pending => ArtifactReviewStatus::Pending,
        };
        let updated = self
            .tasks
            .update_artifact_review(&artifact.id, artifact_status)
            .await?;
        if updated == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }
        let refreshed_artifact = self
            .tasks
            .find_artifact(&artifact.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let target_status = match approval_status {
            TaskApprovalStatus::Rejected => AiTaskStatus::Rejected,
            TaskApprovalStatus::Accepted | TaskApprovalStatus::PartialAccepted => {
                AiTaskStatus::Accepted
            }
            TaskApprovalStatus::Pending => task.status,
        };
        task.status
            .transition(target_status)
            .map_err(|_| state_invalid(task.status.as_str(), target_status.as_str(), trace))?;
        self.tasks
            .update_task_completed(&task.id, target_status, Some(&now))
            .await?;

        let after = json!({
            "approval_status": approval_status.as_str(),
            "run_id": run.id,
            "artifact_id": artifact.id,
            "accepted_items": input.accepted_items,
        });
        let mut entry = AuditEntry::new(
            ActorType::User,
            "ai_task.review_decided",
            "ai_task",
            OperationStatus::Success,
            None,
            Some(after),
        )
        .with_resource_id(task.id.clone())
        .with_actor_source("user")
        .with_trace_id(trace.as_str());
        entry.actor_id = input.reviewer_id.clone();
        entry.reason = comment.clone();
        self.audit.record(entry).await?;

        self.record_event(
            &task,
            "ai_task.reviewed",
            Some(json!({
                "run_id": run.id,
                "artifact_id": artifact.id,
                "approval_status": approval_status.as_str(),
            })),
        )
        .await?;

        let updated_task = self
            .tasks
            .find_by_id(&task.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        Ok(ReviewDecisionOutcome {
            task: updated_task,
            approval,
            artifact: refreshed_artifact,
        })
    }

    /// 经 W2 公开服务把已通过验收的产出物写回业务表，生成不可变新版本。
    ///
    /// 写回前做版本冲突校验：目标对象当前版本已偏离任务基准版本时返回
    /// `VERSION_CONFLICT`，不生成新版本、不覆盖历史。
    pub async fn writeback(
        &self,
        task_id: &str,
        trace: &TraceId,
    ) -> Result<WritebackOutcome, AppError> {
        let task = self
            .tasks
            .find_by_id(task_id.trim())
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        if !matches!(task.status, AiTaskStatus::Accepted) {
            return Err(state_invalid(task.status.as_str(), "accepted", trace));
        }

        let run =
            self.tasks.latest_run(&task.id).await?.ok_or_else(|| {
                AppError::from_code(ErrorCode::PRECONDITION_FAILED, trace.clone())
            })?;
        let approval = self
            .tasks
            .latest_task_approval(&run.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PRECONDITION_FAILED, trace.clone()))?;
        if !matches!(
            approval.approval_status,
            TaskApprovalStatus::Accepted | TaskApprovalStatus::PartialAccepted
        ) {
            return Err(AppError::from_code(
                ErrorCode::PRECONDITION_FAILED,
                trace.clone(),
            ));
        }

        let artifact = self.approved_artifact(&run, trace).await?;
        let target_type = artifact.target_object_type.clone().ok_or_else(|| {
            validation_failed("target_object_type", "产出物缺少写回目标类型", trace)
        })?;
        let target_id = artifact
            .target_object_id
            .clone()
            .ok_or_else(|| validation_failed("target_object_id", "产出物缺少写回目标 ID", trace))?;

        let baseline_revision = artifact
            .artifact_version
            .as_deref()
            .and_then(|v| v.trim().parse::<i64>().ok());

        // 写回前版本冲突校验（docs/05 §8.8）：基准版本存在时，当前版本必须仍等于基准版本。
        if let Some(baseline) = baseline_revision {
            let current = self
                .writeback
                .read_current_revision(&target_type, &target_id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
            if current != baseline {
                return Err(AppError::new(
                    ErrorCode::VERSION_CONFLICT,
                    "目标对象版本已变化，请刷新后重试",
                    Some(json!({
                        "target_object_type": target_type,
                        "target_object_id": target_id,
                        "baseline_revision": baseline,
                        "current_revision": current,
                    })),
                    trace.clone(),
                ));
            }
        }

        let content_hash = sha256_hex(&artifact.artifact_reference);
        let target = WritebackTarget {
            object_type: target_type,
            object_id: target_id,
            baseline_revision,
        };
        let payload = WritebackPayload {
            artifact_reference: artifact.artifact_reference.clone(),
            accepted_items: Vec::new(),
            content_hash,
        };

        let outcome = self.writeback.create_version(&target, &payload).await?;

        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    "ai_task.writeback",
                    "ai_task",
                    OperationStatus::Success,
                    None,
                    Some(json!({
                        "run_id": run.id,
                        "artifact_id": artifact.id,
                        "new_version_id": outcome.new_version_id,
                        "new_version_number": outcome.new_version_number,
                    })),
                )
                .with_resource_id(task.id.clone())
                .with_trace_id(trace.as_str()),
            )
            .await?;

        self.record_event(
            &task,
            "ai_task.writeback_applied",
            Some(json!({
                "run_id": run.id,
                "artifact_id": artifact.id,
                "new_version_id": outcome.new_version_id,
                "new_version_number": outcome.new_version_number,
            })),
        )
        .await?;

        Ok(outcome)
    }

    async fn resolve_run(
        &self,
        task: &AiTaskRecord,
        run_id: Option<&str>,
        trace: &TraceId,
    ) -> Result<AiTaskRunRecord, AppError> {
        let run = match run_id {
            Some(id) => self
                .tasks
                .find_run(id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?,
            None => self.tasks.latest_run(&task.id).await?.ok_or_else(|| {
                AppError::from_code(ErrorCode::PRECONDITION_FAILED, trace.clone())
            })?,
        };
        if run.ai_task_id != task.id {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }
        if run.execution_status != domain::status::AiTaskRunStatus::Succeeded {
            return Err(state_invalid(
                run.execution_status.as_str(),
                "succeeded",
                trace,
            ));
        }
        Ok(run)
    }

    async fn resolve_artifact(
        &self,
        run: &AiTaskRunRecord,
        artifact_id: Option<&str>,
        trace: &TraceId,
    ) -> Result<AiTaskArtifactRecord, AppError> {
        let artifact = match artifact_id {
            Some(id) => self
                .tasks
                .find_artifact(id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?,
            None => {
                let artifacts = self.tasks.list_artifacts(&run.id).await?;
                artifacts.into_iter().next().ok_or_else(|| {
                    AppError::from_code(ErrorCode::PRECONDITION_FAILED, trace.clone())
                })?
            }
        };
        if artifact.ai_task_run_id != run.id {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }
        if artifact.review_status != ArtifactReviewStatus::Pending {
            return Err(state_invalid(
                artifact.review_status.as_str(),
                "pending",
                trace,
            ));
        }
        Ok(artifact)
    }

    async fn approved_artifact(
        &self,
        run: &AiTaskRunRecord,
        trace: &TraceId,
    ) -> Result<AiTaskArtifactRecord, AppError> {
        let artifacts = self.tasks.list_artifacts(&run.id).await?;
        artifacts
            .into_iter()
            .find(|a| {
                matches!(
                    a.review_status,
                    ArtifactReviewStatus::Accepted | ArtifactReviewStatus::PartialAccepted
                )
            })
            .ok_or_else(|| AppError::from_code(ErrorCode::PRECONDITION_FAILED, trace.clone()))
    }

    async fn record_event(
        &self,
        task: &AiTaskRecord,
        event_type: &str,
        extra: Option<serde_json::Value>,
    ) -> Result<(), AppError> {
        let mut payload = json!({
            "ai_task_id": task.id,
            "task_type": task.task_type,
            "connection_type": task.connection_type,
            "task_status": task.status.as_str(),
        });
        if let (Some(obj), Some(extra)) = (payload.as_object_mut(), extra) {
            if let Some(extra_obj) = extra.as_object() {
                for (k, v) in extra_obj {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }
        self.outbox
            .create(domain::repository::NewOutboxEvent {
                id: new_uuid(),
                aggregate_type: "ai_task".to_owned(),
                aggregate_id: task.id.clone(),
                event_type: event_type.to_owned(),
                event_version: 1,
                payload_json: serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned()),
            })
            .await?;
        Ok(())
    }
}

fn normalize_comment(raw: Option<String>, trace: &TraceId) -> Result<Option<String>, AppError> {
    match raw {
        Some(value) => {
            let trimmed = value.trim().to_owned();
            if trimmed.is_empty() {
                Ok(None)
            } else if trimmed.chars().count() > COMMENT_MAX {
                Err(validation_failed(
                    "comment",
                    &format!("原因不能超过 {COMMENT_MAX} 字"),
                    trace,
                ))
            } else {
                Ok(Some(trimmed))
            }
        }
        None => Ok(None),
    }
}

fn validation_failed(field: &str, message: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        message,
        Some(json!({ "field": field })),
        trace.clone(),
    )
}

fn state_invalid(from: &str, to: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::WORKFLOW_STATE_INVALID,
        format!("非法任务状态迁移：{from} -> {to}"),
        Some(json!({ "from": from, "to": to })),
        trace.clone(),
    )
}

/// SHA-256 十六进制摘要（产出物内容完整性校验；不涉及凭据明文，docs/16 §4.1）。
fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(input.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_trimming_and_length() {
        let trace = TraceId::generate();
        assert!(normalize_comment(Some("   ".to_owned()), &trace)
            .expect("ok")
            .is_none());
        let long = Some("x".repeat(COMMENT_MAX + 1));
        assert!(normalize_comment(long, &trace).is_err());
    }
}
