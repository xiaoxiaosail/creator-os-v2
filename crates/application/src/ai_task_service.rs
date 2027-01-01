//! AI 任务生命周期用例服务（docs/05 §8.1–8.8、docs/07 §5.14–5.17、docs/10 §8.1）。
//!
//! 职责：任务创建与上下文快照装配、提交、MCP 客户端可见性查询、领取与结果回传
//! 编排；状态转移一律先过领域状态机，非法转移拒绝。本层不写 SQL、不接触网络 /
//! 文件系统；产出物只写 `ai_task_artifacts`（待审核），不直接写业务表；凭据、
//! Token、成本不进入任务记录与事件载荷。

use domain::ai_task::{ContextBuildPort, ContextResourceInput};
use domain::repository::{
    AiTaskArtifactRecord, AiTaskListFilter, AiTaskRecord, AiTaskRepository, AiTaskRunRecord,
    NewAiTask, NewAiTaskArtifact, NewAiTaskRun, NewOutboxEvent, OutboxRepository,
};
use domain::status::{AiTaskRunStatus, AiTaskStatus, ArtifactReviewStatus};
use serde_json::json;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 允许的任务类型（docs/08 §7.2；新增类型须先更新规范再启用）。
const ALLOWED_TASK_TYPES: &[&str] = &[
    "deep_research",
    "copywriting",
    "copy_revision",
    "storyboard_analysis",
    "content_scoring",
    "prediction_explanation",
    "review_analysis",
    "data_analysis",
];

/// 允许的连接类型（docs/04 V1.2.5 `connection_type`）。
const ALLOWED_CONNECTION_TYPES: &[&str] = &["external_mcp", "direct_api", "manual"];

/// 结果回传状态（docs/07 §5.17 `result_status`）。
const RESULT_SUCCEEDED: &str = "succeeded";
const RESULT_WAITING_INPUT: &str = "waiting_input";
const RESULT_FAILED: &str = "failed";

const NAME_MAX: usize = 100;
const SUMMARY_MAX: usize = 1000;

/// 创建 AI 任务入参。
#[derive(Debug, Clone)]
pub struct CreateAiTaskInput {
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
    pub resources: Vec<ContextResourceInput>,
    pub created_by: Option<String>,
}

/// 领取任务入参。
#[derive(Debug, Clone)]
pub struct ClaimTaskInput {
    pub client_id: String,
    pub idempotency_key: Option<String>,
}

/// 回传产出物入参。
#[derive(Debug, Clone)]
pub struct SubmitArtifactInput {
    pub artifact_type: String,
    pub artifact_reference: String,
    pub artifact_version: Option<String>,
    pub target_object_type: Option<String>,
    pub target_object_id: Option<String>,
}

/// 提交任务结果入参（docs/07 §5.17）。
#[derive(Debug, Clone)]
pub struct SubmitResultInput {
    pub task_id: String,
    pub run_id: String,
    pub client_id: String,
    pub result_status: String,
    pub artifact: Option<SubmitArtifactInput>,
    pub question: Option<String>,
    pub error_message: Option<String>,
    pub idempotency_key: Option<String>,
}

/// 领取结果：任务记录 + 本次（或重放的）执行记录。
#[derive(Debug, Clone)]
pub struct ClaimOutcome {
    pub task: AiTaskRecord,
    pub run: AiTaskRunRecord,
}

/// 结果回传结果。
#[derive(Debug, Clone)]
pub struct SubmissionOutcome {
    pub task_status: AiTaskStatus,
    pub run_status: AiTaskRunStatus,
    pub review_required: bool,
    pub artifact_id: Option<String>,
}

/// AI 任务用例服务。
pub struct AiTaskService<Tasks, Outbox, Ctx> {
    tasks: Tasks,
    outbox: Outbox,
    context: Ctx,
}

impl<Tasks, Outbox, Ctx> AiTaskService<Tasks, Outbox, Ctx>
where
    Tasks: AiTaskRepository,
    Outbox: OutboxRepository,
    Ctx: ContextBuildPort,
{
    pub fn new(tasks: Tasks, outbox: Outbox, context: Ctx) -> Self {
        Self {
            tasks,
            outbox,
            context,
        }
    }

    /// 创建待提交（`pending_submit`）任务；上下文清单经端口裁剪后只存引用快照。
    pub async fn create_task(
        &self,
        input: CreateAiTaskInput,
        trace: &TraceId,
    ) -> Result<AiTaskRecord, AppError> {
        let task_name = input.task_name.trim().to_owned();
        if task_name.is_empty() || task_name.len() > NAME_MAX {
            return Err(validation_failed(
                "task_name",
                "任务名不能为空且不超过 100 字",
                trace,
            ));
        }
        let task_type = input.task_type.trim().to_owned();
        if !ALLOWED_TASK_TYPES.contains(&task_type.as_str()) {
            return Err(validation_failed(
                "task_type",
                "任务类型不在允许集合",
                trace,
            ));
        }
        let source_module = input.source_module.trim().to_owned();
        if source_module.is_empty() {
            return Err(validation_failed(
                "source_module",
                "来源模块不能为空",
                trace,
            ));
        }
        let connection_type = input.connection_type.trim().to_owned();
        if !ALLOWED_CONNECTION_TYPES.contains(&connection_type.as_str()) {
            return Err(validation_failed(
                "connection_type",
                "连接类型不在允许集合",
                trace,
            ));
        }
        if connection_type == "direct_api"
            && (input.provider_id.is_none() || input.model_id.is_none())
        {
            return Err(validation_failed(
                "provider_id",
                "直接 API 任务必须关联 Provider 与模型",
                trace,
            ));
        }
        let input_summary = input
            .input_summary
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(SUMMARY_MAX).collect::<String>());

        let snapshot = self.context.build(&input.resources)?;
        let input_reference = serde_json::to_string(&snapshot)
            .map_err(|_| AppError::from_code(ErrorCode::INTERNAL_ERROR, trace.clone()))?;

        let task = self
            .tasks
            .create(NewAiTask {
                id: new_uuid(),
                task_name,
                task_type,
                connection_type,
                provider_id: input.provider_id,
                model_id: input.model_id,
                client_id: None,
                source_module,
                source_object_type: input.source_object_type,
                source_object_id: input.source_object_id,
                related_project_id: input.related_project_id,
                status: AiTaskStatus::PendingSubmit,
                priority: input.priority.unwrap_or(0),
                input_summary,
                input_reference: Some(input_reference),
                created_by: input.created_by,
            })
            .await?;

        Ok(task)
    }

    /// 用户确认提交：`pending_submit → submitted`。
    pub async fn submit_task(&self, id: &str, trace: &TraceId) -> Result<AiTaskRecord, AppError> {
        let task = self
            .tasks
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        task.status
            .transition(AiTaskStatus::Submitted)
            .map_err(|_| state_invalid(task.status.as_str(), "submitted", trace))?;

        self.tasks
            .update_status(id, AiTaskStatus::Submitted)
            .await?;
        let submitted = self
            .tasks
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        self.record_event(
            &submitted,
            "ai_task.submitted",
            Some(json!({ "task_status": submitted.status.as_str() })),
        )
        .await?;

        Ok(submitted)
    }

    /// 面板分页查询任务（不做 MCP 客户端可见性裁剪）。
    pub async fn list(
        &self,
        filter: &AiTaskListFilter,
        page: &ValidatedPage,
    ) -> Result<PageResult<AiTaskRecord>, AppError> {
        self.tasks.list(filter, page).await
    }

    /// 面板按 ID 读取任务。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<AiTaskRecord, AppError> {
        self.tasks
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 查询任务最新一条执行记录。
    pub async fn latest_run(&self, task_id: &str) -> Result<Option<AiTaskRunRecord>, AppError> {
        self.tasks.latest_run(task_id).await
    }

    /// 查询某条执行记录的产出物。
    pub async fn list_artifacts(
        &self,
        run_id: &str,
    ) -> Result<Vec<AiTaskArtifactRecord>, AppError> {
        self.tasks.list_artifacts(run_id).await
    }

    /// MCP 客户端可见任务分页（docs/07 §5.14）。
    pub async fn list_visible(
        &self,
        client_id: &str,
        filter: &AiTaskListFilter,
        page: &ValidatedPage,
    ) -> Result<PageResult<AiTaskRecord>, AppError> {
        self.tasks.list_visible(client_id, filter, page).await
    }

    /// 按 ID 读取当前 MCP 客户端可见任务。
    ///
    /// 仅 `external_mcp` 通道、未领取的 `submitted` 或已分配当前客户端的任务可见；
    /// 草稿（`pending_submit`）与直接 API 任务对 MCP 通道视为不存在（`NOT_FOUND`），
    /// 已被其他客户端领取的任务返回 `PERMISSION_DENIED`。
    pub async fn get_claimable(
        &self,
        id: &str,
        client_id: &str,
        trace: &TraceId,
    ) -> Result<AiTaskRecord, AppError> {
        let task = self
            .tasks
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let channel_out_of_scope =
            task.status == AiTaskStatus::PendingSubmit || task.connection_type != "external_mcp";
        if channel_out_of_scope {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        let visible = self.tasks.find_visible(id, client_id).await?;
        match visible {
            Some(visible) => Ok(visible),
            None => Err(AppError::new(
                ErrorCode::PERMISSION_DENIED,
                "当前客户端不可见该任务",
                Some(json!({ "task_id": id })),
                trace.clone(),
            )),
        }
    }

    /// 领取任务：`submitted → running`，创建一条执行记录；同客户端幂等键重放既有 run。
    pub async fn claim(
        &self,
        id: &str,
        input: ClaimTaskInput,
        trace: &TraceId,
    ) -> Result<ClaimOutcome, AppError> {
        let task = self.get_claimable(id, &input.client_id, trace).await?;

        // 同客户端重复领取：已有执行记录时按幂等键重放。
        if let Some(key) = input.idempotency_key.as_deref().filter(|k| !k.is_empty()) {
            if let Some(run) = self.tasks.find_run_by_idempotency(id, key).await? {
                return Ok(ClaimOutcome { task, run });
            }
        }

        if task.status != AiTaskStatus::Submitted {
            return Err(match task.client_id.as_deref() {
                Some(owner) if owner == input.client_id => {
                    state_invalid(task.status.as_str(), "running（已由本客户端领取）", trace)
                }
                _ => AppError::new(
                    ErrorCode::CONFLICT,
                    "任务已被其他客户端领取",
                    Some(json!({ "task_id": id })),
                    trace.clone(),
                ),
            });
        }

        task.status
            .transition(AiTaskStatus::Running)
            .map_err(|_| state_invalid(task.status.as_str(), "running", trace))?;

        let affected = self
            .tasks
            .claim(id, &input.client_id, &current_timestamp_iso())
            .await?;
        if affected == 0 {
            return Err(AppError::new(
                ErrorCode::CONFLICT,
                "任务已被其他客户端领取",
                Some(json!({ "task_id": id })),
                trace.clone(),
            ));
        }

        let run_number = self.tasks.next_run_number(id).await?;
        let snapshot = json!({
            "client_id": input.client_id,
            "transport": "mcp",
            "claimed_at": current_timestamp_iso(),
        });
        let run = self
            .tasks
            .create_run(NewAiTaskRun {
                id: new_uuid(),
                ai_task_id: id.to_owned(),
                run_number,
                connection_snapshot_json: serde_json::to_string(&snapshot).ok(),
                input_snapshot_json: task.input_reference.clone(),
                execution_status: AiTaskRunStatus::Running,
                idempotency_key: input.idempotency_key,
                started_at: Some(current_timestamp_iso()),
            })
            .await?;

        let task = self
            .tasks
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.record_event(
            &task,
            "ai_task.status_changed",
            Some(json!({ "run_id": run.id, "task_status": task.status.as_str() })),
        )
        .await?;

        Ok(ClaimOutcome { task, run })
    }

    /// 回传执行结果：产出物待审核；不直接写业务表（docs/07 §5.17、docs/10 §8.1）。
    pub async fn submit_result(
        &self,
        input: SubmitResultInput,
        trace: &TraceId,
    ) -> Result<SubmissionOutcome, AppError> {
        let task = self
            .get_claimable(&input.task_id, &input.client_id, trace)
            .await?;
        let run = self
            .tasks
            .find_run(&input.run_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if run.ai_task_id != task.id {
            return Err(AppError::new(
                ErrorCode::CONFLICT,
                "执行记录不属于该任务",
                Some(json!({ "run_id": input.run_id })),
                trace.clone(),
            ));
        }
        if !matches!(
            run.execution_status,
            AiTaskRunStatus::Pending | AiTaskRunStatus::Running | AiTaskRunStatus::WaitingInput
        ) {
            return Err(state_invalid(
                run.execution_status.as_str(),
                "终态执行记录不可回传",
                trace,
            ));
        }

        match input.result_status.as_str() {
            RESULT_SUCCEEDED => {
                self.submit_succeeded(task, run, input.artifact, trace)
                    .await
            }
            RESULT_WAITING_INPUT => {
                self.submit_waiting_input(task, run, input.question, trace)
                    .await
            }
            RESULT_FAILED => {
                self.submit_failed(task, run, input.error_message, trace)
                    .await
            }
            _ => Err(validation_failed(
                "result_status",
                "结果状态必须为 succeeded / waiting_input / failed",
                trace,
            )),
        }
    }

    async fn submit_succeeded(
        &self,
        task: AiTaskRecord,
        run: AiTaskRunRecord,
        artifact: Option<SubmitArtifactInput>,
        trace: &TraceId,
    ) -> Result<SubmissionOutcome, AppError> {
        let mut artifact_id = None;
        if let Some(artifact) = artifact {
            let artifact_type = artifact.artifact_type.trim().to_owned();
            let artifact_reference = artifact.artifact_reference.trim().to_owned();
            if artifact_type.is_empty() || artifact_reference.is_empty() {
                return Err(validation_failed(
                    "artifact",
                    "产出物类型与引用不能为空",
                    trace,
                ));
            }
            let record = self
                .tasks
                .create_artifact(NewAiTaskArtifact {
                    id: new_uuid(),
                    ai_task_run_id: run.id.clone(),
                    artifact_type,
                    artifact_reference,
                    artifact_version: artifact.artifact_version,
                    target_object_type: artifact.target_object_type,
                    target_object_id: artifact.target_object_id,
                    review_status: ArtifactReviewStatus::Pending,
                })
                .await?;
            artifact_id = Some(record.id);
        }

        let now = current_timestamp_iso();
        self.tasks
            .update_run(
                &run.id,
                AiTaskRunStatus::Succeeded,
                None,
                None,
                None,
                Some(&now),
            )
            .await?;

        task.status
            .transition(AiTaskStatus::PendingReview)
            .map_err(|_| state_invalid(task.status.as_str(), "pending_review", trace))?;
        self.tasks
            .update_task_completed(&task.id, AiTaskStatus::PendingReview, None)
            .await?;

        let task = self
            .tasks
            .find_by_id(&task.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.record_event(
            &task,
            "ai_task.completed",
            Some(json!({ "run_id": run.id, "artifact_id": artifact_id })),
        )
        .await?;

        Ok(SubmissionOutcome {
            task_status: task.status,
            run_status: AiTaskRunStatus::Succeeded,
            review_required: true,
            artifact_id,
        })
    }

    async fn submit_waiting_input(
        &self,
        task: AiTaskRecord,
        run: AiTaskRunRecord,
        question: Option<String>,
        trace: &TraceId,
    ) -> Result<SubmissionOutcome, AppError> {
        let question = question
            .map(|q| q.trim().to_owned())
            .filter(|q| !q.is_empty());
        let output_snapshot = question
            .as_deref()
            .map(|q| serde_json::to_string(&json!({ "question": q })).unwrap_or_default());

        self.tasks
            .update_run(
                &run.id,
                AiTaskRunStatus::WaitingInput,
                None,
                None,
                output_snapshot.as_deref(),
                None,
            )
            .await?;

        task.status
            .transition(AiTaskStatus::WaitingInput)
            .map_err(|_| state_invalid(task.status.as_str(), "waiting_input", trace))?;
        self.tasks
            .update_status(&task.id, AiTaskStatus::WaitingInput)
            .await?;

        let task = self
            .tasks
            .find_by_id(&task.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.record_event(
            &task,
            "ai_task.status_changed",
            Some(json!({ "run_id": run.id, "task_status": "waiting_input" })),
        )
        .await?;

        Ok(SubmissionOutcome {
            task_status: task.status,
            run_status: AiTaskRunStatus::WaitingInput,
            review_required: false,
            artifact_id: None,
        })
    }

    async fn submit_failed(
        &self,
        task: AiTaskRecord,
        run: AiTaskRunRecord,
        error_message: Option<String>,
        trace: &TraceId,
    ) -> Result<SubmissionOutcome, AppError> {
        let now = current_timestamp_iso();
        let safe_message = error_message
            .map(|m| m.trim().to_owned())
            .filter(|m| !m.is_empty())
            .map(|m| m.chars().take(SUMMARY_MAX).collect::<String>());

        self.tasks
            .update_run(
                &run.id,
                AiTaskRunStatus::Failed,
                Some("AI_TASK_FAILED"),
                safe_message.as_deref(),
                None,
                Some(&now),
            )
            .await?;

        task.status
            .transition(AiTaskStatus::Failed)
            .map_err(|_| state_invalid(task.status.as_str(), "failed", trace))?;
        self.tasks
            .update_task_completed(&task.id, AiTaskStatus::Failed, Some(&now))
            .await?;

        let task = self
            .tasks
            .find_by_id(&task.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.record_event(
            &task,
            "ai_task.failed",
            Some(json!({ "run_id": run.id, "task_status": "failed" })),
        )
        .await?;

        Ok(SubmissionOutcome {
            task_status: task.status,
            run_status: AiTaskRunStatus::Failed,
            review_required: false,
            artifact_id: None,
        })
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
        if let Some(extra) = extra {
            if let (Some(payload_obj), Some(extra_obj)) =
                (payload.as_object_mut(), extra.as_object())
            {
                for (k, v) in extra_obj {
                    payload_obj.insert(k.clone(), v.clone());
                }
            }
        }
        self.outbox
            .create(NewOutboxEvent {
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

#[cfg(test)]
mod tests {
    use super::*;
    use domain::ai_task::{ContextResource, TaskContextSnapshot};
    use domain::repository::{AiTaskArtifactRecord, NewOutboxEvent, OutboxEventRecord};
    use domain::status::{AiTaskStatus, OutboxEventStatus};
    use shared::error::ErrorCode;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut cx) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    struct FakeContext;
    impl ContextBuildPort for FakeContext {
        fn build(
            &self,
            candidates: &[ContextResourceInput],
        ) -> Result<TaskContextSnapshot, AppError> {
            let resources = candidates
                .iter()
                .map(|c| ContextResource {
                    uri: c.uri.clone(),
                    object_type: c.object_type.clone(),
                    object_id: c.object_id.clone(),
                    title: c.title.clone(),
                    included: c.included,
                })
                .collect();
            Ok(TaskContextSnapshot { resources })
        }
    }

    #[derive(Default)]
    struct FakeOutbox {
        events: Mutex<Vec<String>>,
    }
    impl OutboxRepository for FakeOutbox {
        async fn create(&self, new: NewOutboxEvent) -> Result<OutboxEventRecord, AppError> {
            let record = OutboxEventRecord {
                id: new.id,
                aggregate_type: new.aggregate_type,
                aggregate_id: new.aggregate_id,
                event_type: new.event_type,
                event_version: new.event_version,
                payload_json: new.payload_json,
                status: OutboxEventStatus::Pending,
                created_at: "2027-01-01T00:00:00Z".to_owned(),
                published_at: None,
                attempt_count: 0,
                last_error: None,
            };
            self.events.lock().expect("lock").push(record.id.clone());
            Ok(record)
        }
        async fn claim_pending(&self, _limit: u32) -> Result<Vec<OutboxEventRecord>, AppError> {
            Ok(Vec::new())
        }
        async fn mark_published(&self, _id: &str, _now: &str) -> Result<(), AppError> {
            Ok(())
        }
        async fn mark_failed(
            &self,
            _id: &str,
            _error: &str,
            _retryable: bool,
            _now: &str,
            _max_attempts: u32,
        ) -> Result<(), AppError> {
            Ok(())
        }
    }

    fn base_input() -> CreateAiTaskInput {
        CreateAiTaskInput {
            task_name: "分析选题".to_owned(),
            task_type: "copywriting".to_owned(),
            connection_type: "external_mcp".to_owned(),
            provider_id: None,
            model_id: None,
            source_module: "topic".to_owned(),
            source_object_type: Some("topic".to_owned()),
            source_object_id: Some("t1".to_owned()),
            related_project_id: Some("p1".to_owned()),
            priority: None,
            input_summary: None,
            resources: Vec::new(),
            created_by: None,
        }
    }

    #[test]
    fn rejects_unknown_task_type_and_direct_api_without_model() {
        let tasks = FakeTaskRepo::default();
        let outbox = FakeOutbox::default();
        let service = AiTaskService::new(tasks, outbox, FakeContext);
        let trace = TraceId::generate();

        let mut bad_type = base_input();
        bad_type.task_type = "not_a_type".to_owned();
        let err = block_on(service.create_task(bad_type, &trace)).expect_err("reject type");
        assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

        let mut direct_api = base_input();
        direct_api.connection_type = "direct_api".to_owned();
        let err = block_on(service.create_task(direct_api, &trace)).expect_err("reject direct api");
        assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);
    }

    #[test]
    fn draft_starts_pending_submit_and_submit_transitions_to_submitted() {
        let tasks = FakeTaskRepo::default();
        let outbox = FakeOutbox::default();
        let service = AiTaskService::new(tasks, outbox, FakeContext);
        let trace = TraceId::generate();

        let created = block_on(service.create_task(base_input(), &trace)).expect("create");
        assert_eq!(created.status, AiTaskStatus::PendingSubmit);

        let submitted = block_on(service.submit_task(&created.id, &trace)).expect("submit");
        assert_eq!(submitted.status, AiTaskStatus::Submitted);

        // 重复提交：submitted 不可再回到 pending_submit，非法迁移被拒绝。
        let err = block_on(service.submit_task(&created.id, &trace)).expect_err("illegal resubmit");
        assert_eq!(err.code.as_str(), ErrorCode::WORKFLOW_STATE_INVALID.code);
    }

    // 最小内存 Fake 仓储：仅支撑本文件用例的状态流转断言。
    #[derive(Default)]
    struct FakeTaskRepo {
        tasks: Mutex<HashMap<String, AiTaskRecord>>,
        runs: Mutex<Vec<AiTaskRunRecord>>,
        artifacts: Mutex<Vec<AiTaskArtifactRecord>>,
        approvals: Mutex<Vec<domain::repository::TaskApprovalRecord>>,
    }

    impl AiTaskRepository for FakeTaskRepo {
        async fn create(&self, new: NewAiTask) -> Result<AiTaskRecord, AppError> {
            let record = AiTaskRecord {
                id: new.id,
                task_name: new.task_name,
                task_type: new.task_type,
                connection_type: new.connection_type,
                provider_id: new.provider_id,
                model_id: new.model_id,
                client_id: new.client_id,
                source_module: new.source_module,
                source_object_type: new.source_object_type,
                source_object_id: new.source_object_id,
                related_project_id: new.related_project_id,
                status: new.status,
                priority: new.priority,
                input_summary: new.input_summary,
                input_reference: new.input_reference,
                created_by: new.created_by,
                started_at: None,
                completed_at: None,
                created_at: "2027-01-01T00:00:00Z".to_owned(),
                updated_at: "2027-01-01T00:00:00Z".to_owned(),
            };
            self.tasks
                .lock()
                .expect("lock")
                .insert(record.id.clone(), record.clone());
            Ok(record)
        }
        async fn find_by_id(&self, id: &str) -> Result<Option<AiTaskRecord>, AppError> {
            Ok(self.tasks.lock().expect("lock").get(id).cloned())
        }
        async fn update_status(&self, id: &str, status: AiTaskStatus) -> Result<(), AppError> {
            if let Some(record) = self.tasks.lock().expect("lock").get_mut(id) {
                record.status = status;
            }
            Ok(())
        }
        async fn update_task_completed(
            &self,
            id: &str,
            status: AiTaskStatus,
            _completed_at: Option<&str>,
        ) -> Result<(), AppError> {
            self.update_status(id, status).await
        }
        async fn list(
            &self,
            _filter: &AiTaskListFilter,
            _page: &ValidatedPage,
        ) -> Result<PageResult<AiTaskRecord>, AppError> {
            Ok(PageResult {
                items: Vec::new(),
                total: 0,
                page: 1,
                page_size: 20,
            })
        }
        async fn list_visible(
            &self,
            _client_id: &str,
            _filter: &AiTaskListFilter,
            _page: &ValidatedPage,
        ) -> Result<PageResult<AiTaskRecord>, AppError> {
            Ok(PageResult {
                items: Vec::new(),
                total: 0,
                page: 1,
                page_size: 20,
            })
        }
        async fn find_visible(
            &self,
            id: &str,
            _client_id: &str,
        ) -> Result<Option<AiTaskRecord>, AppError> {
            Ok(self.tasks.lock().expect("lock").get(id).cloned())
        }
        async fn claim(&self, id: &str, client_id: &str, _now: &str) -> Result<u32, AppError> {
            let mut guard = self.tasks.lock().expect("lock");
            if let Some(record) = guard.get_mut(id) {
                if record.status == AiTaskStatus::Submitted {
                    record.client_id = Some(client_id.to_owned());
                    record.status = AiTaskStatus::Running;
                    return Ok(1);
                }
            }
            Ok(0)
        }
        async fn next_run_number(&self, ai_task_id: &str) -> Result<i32, AppError> {
            Ok(self
                .runs
                .lock()
                .expect("lock")
                .iter()
                .filter(|r| r.ai_task_id == ai_task_id)
                .map(|r| r.run_number)
                .max()
                .unwrap_or(0)
                + 1)
        }
        async fn create_run(&self, new: NewAiTaskRun) -> Result<AiTaskRunRecord, AppError> {
            let record = AiTaskRunRecord {
                id: new.id,
                ai_task_id: new.ai_task_id,
                run_number: new.run_number,
                connection_snapshot_json: new.connection_snapshot_json,
                input_snapshot_json: new.input_snapshot_json,
                output_snapshot_json: None,
                execution_status: new.execution_status,
                idempotency_key: new.idempotency_key,
                started_at: new.started_at,
                completed_at: None,
                error_code: None,
                error_message: None,
                created_at: "2027-01-01T00:00:00Z".to_owned(),
            };
            self.runs.lock().expect("lock").push(record.clone());
            Ok(record)
        }
        async fn find_run(&self, id: &str) -> Result<Option<AiTaskRunRecord>, AppError> {
            Ok(self
                .runs
                .lock()
                .expect("lock")
                .iter()
                .find(|r| r.id == id)
                .cloned())
        }
        async fn find_run_by_idempotency(
            &self,
            ai_task_id: &str,
            key: &str,
        ) -> Result<Option<AiTaskRunRecord>, AppError> {
            Ok(self
                .runs
                .lock()
                .expect("lock")
                .iter()
                .find(|r| r.ai_task_id == ai_task_id && r.idempotency_key.as_deref() == Some(key))
                .cloned())
        }
        async fn update_run(
            &self,
            id: &str,
            status: AiTaskRunStatus,
            _error_code: Option<&str>,
            _error_message: Option<&str>,
            _output_snapshot_json: Option<&str>,
            _completed_at: Option<&str>,
        ) -> Result<(), AppError> {
            if let Some(run) = self
                .runs
                .lock()
                .expect("lock")
                .iter_mut()
                .find(|r| r.id == id)
            {
                run.execution_status = status;
            }
            Ok(())
        }
        async fn latest_run(&self, ai_task_id: &str) -> Result<Option<AiTaskRunRecord>, AppError> {
            Ok(self
                .runs
                .lock()
                .expect("lock")
                .iter()
                .filter(|r| r.ai_task_id == ai_task_id)
                .max_by_key(|r| r.run_number)
                .cloned())
        }
        async fn create_artifact(
            &self,
            new: NewAiTaskArtifact,
        ) -> Result<AiTaskArtifactRecord, AppError> {
            let record = AiTaskArtifactRecord {
                id: new.id,
                ai_task_run_id: new.ai_task_run_id,
                artifact_type: new.artifact_type,
                artifact_reference: new.artifact_reference,
                artifact_version: new.artifact_version,
                target_object_type: new.target_object_type,
                target_object_id: new.target_object_id,
                review_status: new.review_status,
                created_at: "2027-01-01T00:00:00Z".to_owned(),
            };
            self.artifacts.lock().expect("lock").push(record.clone());
            Ok(record)
        }
        async fn list_artifacts(
            &self,
            ai_task_run_id: &str,
        ) -> Result<Vec<AiTaskArtifactRecord>, AppError> {
            Ok(self
                .artifacts
                .lock()
                .expect("lock")
                .iter()
                .filter(|a| a.ai_task_run_id == ai_task_run_id)
                .cloned()
                .collect())
        }
        async fn find_artifact(
            &self,
            artifact_id: &str,
        ) -> Result<Option<AiTaskArtifactRecord>, AppError> {
            Ok(self
                .artifacts
                .lock()
                .expect("lock")
                .iter()
                .find(|a| a.id == artifact_id)
                .cloned())
        }
        async fn create_task_approval(
            &self,
            new: domain::repository::NewTaskApproval,
        ) -> Result<domain::repository::TaskApprovalRecord, AppError> {
            let record = domain::repository::TaskApprovalRecord {
                id: new.id,
                ai_task_run_id: new.ai_task_run_id,
                reviewer_id: new.reviewer_id,
                approval_status: new.approval_status,
                review_comment: new.review_comment,
                reviewed_at: Some(new.reviewed_at),
                created_at: "2027-01-01T00:00:00Z".to_owned(),
            };
            self.approvals.lock().expect("lock").push(record.clone());
            Ok(record)
        }
        async fn latest_task_approval(
            &self,
            ai_task_run_id: &str,
        ) -> Result<Option<domain::repository::TaskApprovalRecord>, AppError> {
            Ok(self
                .approvals
                .lock()
                .expect("lock")
                .iter()
                .rfind(|a| a.ai_task_run_id == ai_task_run_id)
                .cloned())
        }
        async fn update_artifact_review(
            &self,
            artifact_id: &str,
            status: domain::status::ArtifactReviewStatus,
        ) -> Result<u32, AppError> {
            let mut artifacts = self.artifacts.lock().expect("lock");
            let mut count = 0u32;
            for artifact in artifacts.iter_mut() {
                if artifact.id == artifact_id {
                    artifact.review_status = status;
                    count += 1;
                }
            }
            Ok(count)
        }
    }
}
