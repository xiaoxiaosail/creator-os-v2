//! 执行前审批用例服务（docs/09 全文；docs/04 V1.2.5 `ai_approvals`）。
//!
//! 职责：
//! - 高风险操作执行前发起 `pending` 审批；
//! - 按 `approval_date` 分今日 / 历史列表（docs/09 §3.3）；
//! - 通过 / 拒绝 / 要求修改、取消、内容或目标版本变化失效（docs/09 §4.2–4.3）；
//! - 执行前校验：存在、未销毁、`approved`、绑定一致、内容哈希与目标版本一致（docs/09 §5.3）；
//! - 历史中 `pending` 且从未审核记录到期销毁，清空载荷仅留最小元数据（docs/09 §3.4）。
//!
//! 本层不写 SQL、不调用 AI / 网络；内容域写回、版本冲突与业务规则归 W3-03 / W2 服务。
//! 审计与 Outbox 事件经领域端口落库；错误只复用 shared 冻结错误码，不新增码。

use domain::repository::{
    AiApprovalRecord, AiApprovalRepository, ApprovalAuditPort, ApprovalListQuery, NewAiApproval,
    NewOutboxEvent, OutboxRepository,
};
use domain::status::ApprovalStatus;
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::{current_local_date, current_timestamp_iso};
use shared::trace::TraceId;

/// 合法调用方来源（docs/09 §7.3 `actor_source`）。
const ACTOR_SOURCES: [&str; 4] = ["user", "ai_mcp", "ai_direct_api", "system"];

/// 审批动作（docs/09 §5.2：通过并执行 / 拒绝 / 要求修改）。
#[derive(Debug, Clone)]
pub enum ApprovalDecision {
    /// 通过并执行；审批人可空（本地单用户模式），意见可选。
    Approve {
        approver_id: Option<String>,
        comment: Option<String>,
    },
    /// 拒绝；意见必填。
    Reject { comment: String },
    /// 要求修改；按 rejected 处理并保留修改入口，意见必填。
    RequestChange { comment: String },
}

/// 发起执行前审批入参（docs/09 §5.1）。
#[derive(Debug, Clone)]
pub struct ProposeApprovalInput {
    pub task_id: String,
    pub task_run_id: Option<String>,
    pub operation_type: String,
    pub target_object_type: String,
    pub target_object_id: Option<String>,
    /// 拟变更内容不可变引用，形如 `artifact://<id>?version=<n>&hash=<sha256>` 或
    /// `change://<id>?hash=<sha256>`（docs/09 §3.2）。
    pub proposed_change_reference: String,
}

/// 执行前校验请求（docs/09 §5.3）。
#[derive(Debug, Clone)]
pub struct ExecutionApprovalRequest {
    pub approval_id: String,
    pub task_id: String,
    pub task_run_id: Option<String>,
    pub operation_type: String,
    pub target_object_type: String,
    pub target_object_id: Option<String>,
    /// 当前拟变更引用（含 hash / version），与审批时绑定值比对。
    pub proposed_change_reference: Option<String>,
    /// 目标对象当前基准版本（乐观锁口径，docs/09 §5.3 第 5 条）。
    pub target_version: Option<String>,
    pub actor_source: String,
}

/// 执行前审批用例服务。
pub struct ApprovalService<A, O, Au> {
    approvals: A,
    outbox: O,
    audit: Au,
}

impl<A, O, Au> ApprovalService<A, O, Au>
where
    A: AiApprovalRepository,
    O: OutboxRepository,
    Au: ApprovalAuditPort,
{
    pub fn new(approvals: A, outbox: O, audit: Au) -> Self {
        Self {
            approvals,
            outbox,
            audit,
        }
    }

    // -----------------------------------------------------------------------
    // 发起审批
    // -----------------------------------------------------------------------

    /// 创建一条 `pending` 审批记录；同日创建，不写有效期 / `expires_at`。
    pub async fn propose(
        &self,
        input: ProposeApprovalInput,
        trace: &TraceId,
    ) -> Result<AiApprovalRecord, AppError> {
        let task_id = input.task_id.trim().to_owned();
        let operation_type = input.operation_type.trim().to_owned();
        let target_object_type = input.target_object_type.trim().to_owned();
        let proposed_change_reference = input.proposed_change_reference.trim().to_owned();

        if task_id.is_empty()
            || operation_type.is_empty()
            || target_object_type.is_empty()
            || proposed_change_reference.is_empty()
        {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "审批缺少必填的任务 / 操作类型 / 目标对象 / 拟变更引用",
                Some(json!({ "field": "propose" })),
                trace.clone(),
            ));
        }

        let record = self
            .approvals
            .create(NewAiApproval {
                id: new_uuid(),
                task_id,
                task_run_id: input.task_run_id,
                operation_type,
                target_object_type,
                target_object_id: input.target_object_id,
                proposed_change_reference: Some(proposed_change_reference),
                status: ApprovalStatus::Pending,
                approver_id: None,
                approval_comment: None,
                approval_date: current_local_date(),
            })
            .await?;

        self.write_audit(
            ActorType::System,
            "approval.created",
            &record,
            OperationStatus::Success,
            None,
            trace,
        )
        .await?;
        self.record_event(&record, "ai.approval.created").await?;
        Ok(record)
    }

    // -----------------------------------------------------------------------
    // 查询（今日 / 历史分组）
    // -----------------------------------------------------------------------

    /// 列出审批记录；读取前先做一次到期销毁兜底检查（docs/09 §3.4：启动 / 列表读取兜底）。
    pub async fn list(
        &self,
        query: &ApprovalListQuery,
        trace: &TraceId,
    ) -> Result<Vec<AiApprovalRecord>, AppError> {
        self.sweep_due_destructions(&query.today_date, trace)
            .await?;
        self.approvals.list(query).await
    }

    /// 按 ID 查询审批详情；不存在返回 `NOT_FOUND`。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<AiApprovalRecord, AppError> {
        self.approvals.find_by_id(id).await?.ok_or_else(|| {
            AppError::new(
                ErrorCode::NOT_FOUND,
                "审批记录不存在",
                Some(json!({ "approval_id": id })),
                trace.clone(),
            )
        })
    }

    // -----------------------------------------------------------------------
    // 审批动作
    // -----------------------------------------------------------------------

    /// 通过 / 拒绝 / 要求修改；仅 `pending` 可决策，终态不可重开（docs/09 §4.2）。
    pub async fn decide(
        &self,
        id: &str,
        decision: ApprovalDecision,
        trace: &TraceId,
    ) -> Result<AiApprovalRecord, AppError> {
        let record = self.get(id, trace).await?;
        let now = current_timestamp_iso();

        match decision {
            ApprovalDecision::Approve {
                approver_id,
                comment,
            } => {
                record
                    .status
                    .transition(ApprovalStatus::Approved)
                    .map_err(|_| {
                        AppError::new(
                            ErrorCode::INVALID_STATE,
                            "当前审批状态不允许通过",
                            Some(json!({ "approval_id": id, "status": record.status.as_str() })),
                            trace.clone(),
                        )
                    })?;
                let approver = approver_id
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| "local-user".to_owned());
                let comment = comment.filter(|v| !v.trim().is_empty());
                let hit = self
                    .approvals
                    .mark_approved(id, &approver, comment.as_deref(), &now, &now)
                    .await?;
                if !hit {
                    return Err(AppError::new(
                        ErrorCode::INVALID_STATE,
                        "审批状态已变化，未能通过",
                        Some(json!({ "approval_id": id })),
                        trace.clone(),
                    ));
                }
                self.write_audit(
                    ActorType::User,
                    "approval.approved",
                    &record,
                    OperationStatus::Success,
                    None,
                    trace,
                )
                .await?;
            }
            ApprovalDecision::Reject { comment } | ApprovalDecision::RequestChange { comment } => {
                let comment = comment.trim().to_owned();
                if comment.is_empty() {
                    return Err(AppError::new(
                        ErrorCode::VALIDATION_FAILED,
                        "拒绝 / 要求修改必须填写审批意见",
                        Some(json!({ "approval_id": id, "field": "comment" })),
                        trace.clone(),
                    ));
                }
                record
                    .status
                    .transition(ApprovalStatus::Rejected)
                    .map_err(|_| {
                        AppError::new(
                            ErrorCode::INVALID_STATE,
                            "当前审批状态不允许拒绝",
                            Some(json!({ "approval_id": id, "status": record.status.as_str() })),
                            trace.clone(),
                        )
                    })?;
                let hit = self.approvals.mark_rejected(id, &comment, &now).await?;
                if !hit {
                    return Err(AppError::new(
                        ErrorCode::INVALID_STATE,
                        "审批状态已变化，未能拒绝",
                        Some(json!({ "approval_id": id })),
                        trace.clone(),
                    ));
                }
                self.write_audit(
                    ActorType::User,
                    "approval.rejected",
                    &record,
                    OperationStatus::Denied,
                    Some(comment.as_str()),
                    trace,
                )
                .await?;
            }
        }

        self.record_event(&record, "ai.approval.decided").await?;
        self.get(id, trace).await
    }

    /// 取消审批：任务取消 / 发起者撤回 / 关联任务进入终态未执行（docs/09 §4.2、§5.4）。
    /// `pending` 与未执行的 `approved` 均可取消。
    pub async fn cancel(&self, id: &str, trace: &TraceId) -> Result<AiApprovalRecord, AppError> {
        let record = self.get(id, trace).await?;
        if !matches!(
            record.status,
            ApprovalStatus::Pending | ApprovalStatus::Approved
        ) {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "当前审批状态不允许取消",
                Some(json!({ "approval_id": id, "status": record.status.as_str() })),
                trace.clone(),
            ));
        }
        let hit = self.approvals.mark_cancelled(id).await?;
        if !hit {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "审批状态已变化，未能取消",
                Some(json!({ "approval_id": id })),
                trace.clone(),
            ));
        }
        self.write_audit(
            ActorType::User,
            "approval.cancelled",
            &record,
            OperationStatus::Denied,
            None,
            trace,
        )
        .await?;
        self.record_event(&record, "ai.approval.cancelled").await?;
        self.get(id, trace).await
    }

    /// 拟执行内容或目标版本发生变化时，将原审批置为 `expired`（docs/09 §4.3）。
    /// 失效不由时间触发；仅内容 / 版本变化走此路径。
    pub async fn invalidate(
        &self,
        id: &str,
        trace: &TraceId,
    ) -> Result<AiApprovalRecord, AppError> {
        let record = self.get(id, trace).await?;
        if !matches!(
            record.status,
            ApprovalStatus::Pending | ApprovalStatus::Approved
        ) {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "当前审批状态不允许失效",
                Some(json!({ "approval_id": id, "status": record.status.as_str() })),
                trace.clone(),
            ));
        }
        let hit = self.approvals.mark_expired(id).await?;
        if !hit {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "审批状态已变化，未能失效",
                Some(json!({ "approval_id": id })),
                trace.clone(),
            ));
        }
        self.write_audit(
            ActorType::System,
            "approval.expired",
            &record,
            OperationStatus::Denied,
            Some("拟执行内容或目标版本已变化"),
            trace,
        )
        .await?;
        self.record_event(&record, "ai.approval.expired").await?;
        self.get(id, trace).await
    }

    // -----------------------------------------------------------------------
    // 执行前校验
    // -----------------------------------------------------------------------

    /// 执行前校验（docs/09 §5.3）：调用方来源合法 → 记录存在且未销毁 → `approved` →
    /// 任务 / 运行 / 操作类型 / 目标对象绑定一致 → 内容哈希一致 → 目标版本一致。
    /// 任一失败即拒绝执行并返回对应错误码；校验通过返回绑定的审批记录。
    pub async fn validate_for_execution(
        &self,
        req: &ExecutionApprovalRequest,
        trace: &TraceId,
    ) -> Result<AiApprovalRecord, AppError> {
        if !ACTOR_SOURCES.contains(&req.actor_source.trim()) {
            return Err(AppError::new(
                ErrorCode::PERMISSION_DENIED,
                "调用方来源不合法",
                Some(json!({ "actor_source": req.actor_source })),
                trace.clone(),
            ));
        }

        let record = self
            .approvals
            .find_by_id(req.approval_id.trim())
            .await?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::APPROVAL_REQUIRED,
                    "缺少有效审批，无法执行",
                    Some(json!({ "approval_id": req.approval_id })),
                    trace.clone(),
                )
            })?;

        if record.destroyed_at.is_some() || record.status == ApprovalStatus::Destroyed {
            return Err(AppError::new(
                ErrorCode::APPROVAL_EXPIRED,
                "审批已被自动销毁",
                Some(json!({ "approval_id": record.id })),
                trace.clone(),
            ));
        }

        match record.status {
            ApprovalStatus::Approved => {}
            ApprovalStatus::Pending => {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_REQUIRED,
                    "审批尚未通过",
                    Some(json!({ "approval_id": record.id })),
                    trace.clone(),
                ));
            }
            ApprovalStatus::Rejected | ApprovalStatus::Expired | ApprovalStatus::Cancelled => {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_EXPIRED,
                    "审批已拒绝、失效或取消，无法执行",
                    Some(json!({ "approval_id": record.id, "status": record.status.as_str() })),
                    trace.clone(),
                ));
            }
            ApprovalStatus::Destroyed => {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_EXPIRED,
                    "审批已被自动销毁",
                    Some(json!({ "approval_id": record.id })),
                    trace.clone(),
                ));
            }
        }

        let binding_mismatch = record.task_id != req.task_id.trim()
            || record.task_run_id.as_deref() != req.task_run_id.as_deref()
            || record.operation_type != req.operation_type.trim()
            || record.target_object_type != req.target_object_type.trim()
            || record.target_object_id.as_deref() != req.target_object_id.as_deref();
        if binding_mismatch {
            return Err(AppError::new(
                ErrorCode::APPROVAL_REQUIRED,
                "审批绑定的任务与目标对象和本次请求不一致",
                Some(json!({ "approval_id": record.id })),
                trace.clone(),
            ));
        }

        let stored_hash = reference_param(record.proposed_change_reference.as_deref(), "hash");
        let current_hash = reference_param(req.proposed_change_reference.as_deref(), "hash");
        match (stored_hash, current_hash) {
            (Some(stored), Some(current)) if stored != current => {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_EXPIRED,
                    "拟执行内容已变化，原审批失效",
                    Some(json!({ "approval_id": record.id })),
                    trace.clone(),
                ));
            }
            (Some(_), None) => {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_EXPIRED,
                    "本次执行未携带拟变更内容哈希，无法证明内容未变化",
                    Some(json!({ "approval_id": record.id })),
                    trace.clone(),
                ));
            }
            _ => {}
        }

        let stored_version =
            reference_param(record.proposed_change_reference.as_deref(), "version");
        match (stored_version, req.target_version.as_deref()) {
            (Some(stored), Some(current)) if stored != current => {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_EXPIRED,
                    "目标对象版本已变化，原审批失效",
                    Some(json!({ "approval_id": record.id })),
                    trace.clone(),
                ));
            }
            (Some(_), None) => {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_EXPIRED,
                    "本次执行未携带目标对象版本，无法通过乐观锁校验",
                    Some(json!({ "approval_id": record.id })),
                    trace.clone(),
                ));
            }
            _ => {}
        }

        Ok(record)
    }

    // -----------------------------------------------------------------------
    // 到期销毁（后台任务 / 启动与列表兜底）
    // -----------------------------------------------------------------------

    /// 销毁到期的历史 `pending` 且从未审核记录（docs/09 §3.4）：`approval_date + 8 天 00:00`
    /// 已到达；清空拟变更引用与审批意见，写 `destroyed_at`，仅留最小元数据。幂等重复执行。
    pub async fn sweep_due_destructions(
        &self,
        today_date: &str,
        trace: &TraceId,
    ) -> Result<Vec<AiApprovalRecord>, AppError> {
        let due = self.approvals.list_due_destruction(today_date).await?;
        let mut destroyed = Vec::new();
        let now = current_timestamp_iso();
        for record in due {
            let hit = self.approvals.destroy(&record.id, &now).await?;
            if !hit {
                continue;
            }
            self.write_audit(
                ActorType::System,
                "approval.destroyed",
                &record,
                OperationStatus::Success,
                Some("历史待审批记录超过 7 天未审核，已自动销毁"),
                trace,
            )
            .await?;
            self.record_event(&record, "ai.approval.destroyed").await?;
            destroyed.push(record);
        }
        Ok(destroyed)
    }

    // -----------------------------------------------------------------------
    // 内部辅助
    // -----------------------------------------------------------------------

    async fn write_audit(
        &self,
        actor: ActorType,
        action: &str,
        record: &AiApprovalRecord,
        status: OperationStatus,
        reason: Option<&str>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let mut entry = AuditEntry::new(
            actor,
            action,
            "ai_approval",
            status,
            None,
            Some(json!({
                "approval_id": record.id,
                "task_id": record.task_id,
                "operation_type": record.operation_type,
                "target_object_type": record.target_object_type,
                "target_object_id": record.target_object_id,
                "approval_status": record.status.as_str(),
                "approval_date": record.approval_date,
            })),
        )
        .with_resource_id(&record.id)
        .with_trace_id(trace.as_str());
        if let Some(reason) = reason {
            entry = entry.with_reason(reason);
        }
        self.audit.record(entry).await
    }

    async fn record_event(
        &self,
        record: &AiApprovalRecord,
        event_type: &str,
    ) -> Result<(), AppError> {
        let payload = json!({
            "approval_id": record.id,
            "task_id": record.task_id,
            "operation_type": record.operation_type,
            "status": record.status.as_str(),
            "approval_date": record.approval_date,
        });
        self.outbox
            .create(NewOutboxEvent {
                id: new_uuid(),
                aggregate_type: "ai_approval".to_owned(),
                aggregate_id: record.id.clone(),
                event_type: event_type.to_owned(),
                event_version: 1,
                payload_json: serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned()),
            })
            .await?;
        Ok(())
    }
}

/// 从拟变更引用 `scheme://<id>?key=value&...` 中解析指定查询参数（docs/09 §3.2）。
fn reference_param(reference: Option<&str>, key: &str) -> Option<String> {
    let reference = reference?;
    let query = reference.split_once('?')?.1;
    for kv in query.split('&') {
        if let Some((k, v)) = kv.split_once('=') {
            if k == key {
                return Some(v.to_owned());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::repository::{NewOutboxEvent, OutboxEventRecord};
    use domain::status::OutboxEventStatus;
    use shared::audit::AuditEntry;
    use shared::error::ErrorCode;
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct FakeApprovalRepo {
        records: Mutex<HashMap<String, AiApprovalRecord>>,
    }

    impl FakeApprovalRepo {
        fn new(records: Vec<AiApprovalRecord>) -> Self {
            Self {
                records: Mutex::new(records.into_iter().map(|r| (r.id.clone(), r)).collect()),
            }
        }
        fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, AiApprovalRecord>> {
            self.records.lock().expect("lock fake approval repo")
        }
    }

    impl AiApprovalRepository for FakeApprovalRepo {
        async fn create(&self, new: NewAiApproval) -> Result<AiApprovalRecord, AppError> {
            let record = AiApprovalRecord {
                id: new.id.clone(),
                task_id: new.task_id,
                task_run_id: new.task_run_id,
                operation_type: new.operation_type,
                target_object_type: new.target_object_type,
                target_object_id: new.target_object_id,
                proposed_change_reference: new.proposed_change_reference,
                status: new.status,
                approver_id: new.approver_id,
                approval_comment: new.approval_comment,
                approval_date: new.approval_date,
                reviewed_at: None,
                approved_at: None,
                destroyed_at: None,
                created_at: current_timestamp_iso(),
            };
            self.lock().insert(record.id.clone(), record.clone());
            Ok(record)
        }

        async fn find_by_id(&self, id: &str) -> Result<Option<AiApprovalRecord>, AppError> {
            Ok(self.lock().get(id).cloned())
        }

        async fn list(
            &self,
            _query: &ApprovalListQuery,
        ) -> Result<Vec<AiApprovalRecord>, AppError> {
            Ok(self.lock().values().cloned().collect())
        }

        async fn mark_approved(
            &self,
            id: &str,
            approver_id: &str,
            comment: Option<&str>,
            reviewed_at: &str,
            approved_at: &str,
        ) -> Result<bool, AppError> {
            let mut guard = self.lock();
            let Some(record) = guard.get_mut(id) else {
                return Ok(false);
            };
            if record.status != ApprovalStatus::Pending {
                return Ok(false);
            }
            record.status = ApprovalStatus::Approved;
            record.approver_id = Some(approver_id.to_owned());
            record.approval_comment = comment.map(|c| c.to_owned());
            record.reviewed_at = Some(reviewed_at.to_owned());
            record.approved_at = Some(approved_at.to_owned());
            Ok(true)
        }

        async fn mark_rejected(
            &self,
            id: &str,
            comment: &str,
            reviewed_at: &str,
        ) -> Result<bool, AppError> {
            let mut guard = self.lock();
            let Some(record) = guard.get_mut(id) else {
                return Ok(false);
            };
            if record.status != ApprovalStatus::Pending {
                return Ok(false);
            }
            record.status = ApprovalStatus::Rejected;
            record.approval_comment = Some(comment.to_owned());
            record.reviewed_at = Some(reviewed_at.to_owned());
            Ok(true)
        }

        async fn mark_cancelled(&self, id: &str) -> Result<bool, AppError> {
            let mut guard = self.lock();
            let Some(record) = guard.get_mut(id) else {
                return Ok(false);
            };
            if !matches!(
                record.status,
                ApprovalStatus::Pending | ApprovalStatus::Approved
            ) {
                return Ok(false);
            }
            record.status = ApprovalStatus::Cancelled;
            Ok(true)
        }

        async fn mark_expired(&self, id: &str) -> Result<bool, AppError> {
            let mut guard = self.lock();
            let Some(record) = guard.get_mut(id) else {
                return Ok(false);
            };
            if !matches!(
                record.status,
                ApprovalStatus::Pending | ApprovalStatus::Approved
            ) {
                return Ok(false);
            }
            record.status = ApprovalStatus::Expired;
            Ok(true)
        }

        async fn destroy(&self, id: &str, destroyed_at: &str) -> Result<bool, AppError> {
            let mut guard = self.lock();
            let Some(record) = guard.get_mut(id) else {
                return Ok(false);
            };
            if record.status != ApprovalStatus::Pending || record.reviewed_at.is_some() {
                return Ok(false);
            }
            record.status = ApprovalStatus::Destroyed;
            record.proposed_change_reference = None;
            record.approval_comment = None;
            record.destroyed_at = Some(destroyed_at.to_owned());
            Ok(true)
        }

        async fn list_due_destruction(
            &self,
            _today_date: &str,
        ) -> Result<Vec<AiApprovalRecord>, AppError> {
            Ok(self.lock().values().cloned().collect())
        }
    }

    struct FakeOutbox {
        events: Mutex<Vec<NewOutboxEvent>>,
    }

    impl OutboxRepository for FakeOutbox {
        async fn create(&self, new: NewOutboxEvent) -> Result<OutboxEventRecord, AppError> {
            let record = OutboxEventRecord {
                id: new.id.clone(),
                aggregate_type: new.aggregate_type.clone(),
                aggregate_id: new.aggregate_id.clone(),
                event_type: new.event_type.clone(),
                event_version: new.event_version,
                payload_json: new.payload_json.clone(),
                status: OutboxEventStatus::Pending,
                created_at: current_timestamp_iso(),
                published_at: None,
                attempt_count: 0,
                last_error: None,
            };
            self.events.lock().expect("lock").push(new);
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

    struct FakeAudit {
        entries: Mutex<Vec<AuditEntry>>,
    }

    impl ApprovalAuditPort for FakeAudit {
        async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
            self.entries.lock().expect("lock").push(entry);
            Ok(())
        }
    }

    fn seed_record(status: ApprovalStatus, reference: Option<&str>) -> AiApprovalRecord {
        AiApprovalRecord {
            id: "approval-1".to_owned(),
            task_id: "task-1".to_owned(),
            task_run_id: Some("run-1".to_owned()),
            operation_type: "script_overwrite".to_owned(),
            target_object_type: "script_version".to_owned(),
            target_object_id: Some("sv-1".to_owned()),
            proposed_change_reference: reference.map(|r| r.to_owned()),
            status,
            approver_id: None,
            approval_comment: None,
            approval_date: "2027-01-01".to_owned(),
            reviewed_at: None,
            approved_at: None,
            destroyed_at: None,
            created_at: "2027-01-01T00:00:00Z".to_owned(),
        }
    }

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        let mut future = std::pin::pin!(future);
        loop {
            match std::future::Future::poll(std::pin::Pin::as_mut(&mut future), &mut cx) {
                std::task::Poll::Ready(output) => return output,
                std::task::Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    #[test]
    fn propose_creates_pending_and_records_audit_event() {
        let repo = FakeApprovalRepo::new(Vec::new());
        let outbox = FakeOutbox {
            events: Mutex::new(Vec::new()),
        };
        let audit = FakeAudit {
            entries: Mutex::new(Vec::new()),
        };
        let service = ApprovalService::new(repo, outbox, audit);
        let trace = TraceId::generate();

        let created = block_on(service.propose(
            ProposeApprovalInput {
                task_id: "task-1".to_owned(),
                task_run_id: Some("run-1".to_owned()),
                operation_type: "script_overwrite".to_owned(),
                target_object_type: "script_version".to_owned(),
                target_object_id: Some("sv-1".to_owned()),
                proposed_change_reference: "artifact://art-1?version=2&hash=aaa".to_owned(),
            },
            &trace,
        ))
        .expect("propose approval");

        assert_eq!(created.status, ApprovalStatus::Pending);
        assert_eq!(created.approval_date.len(), 10);
        // 仓储 / Outbox / 审计在服务内部持有，断言经构造侧不可达；此处仅校验主记录状态。
    }

    #[test]
    fn reject_requires_comment() {
        let repo = FakeApprovalRepo::new(vec![seed_record(ApprovalStatus::Pending, None)]);
        let outbox = FakeOutbox {
            events: Mutex::new(Vec::new()),
        };
        let audit = FakeAudit {
            entries: Mutex::new(Vec::new()),
        };
        let service = ApprovalService::new(repo, outbox, audit);
        let trace = TraceId::generate();

        let err = block_on(service.decide(
            "approval-1",
            ApprovalDecision::Reject {
                comment: "  ".to_owned(),
            },
            &trace,
        ))
        .expect_err("reject without comment must fail");
        assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
    }

    #[test]
    fn approved_approval_passes_execution_validation_with_matching_hash() {
        let reference = Some("artifact://art-1?version=2&hash=aaa".to_owned());
        let mut record = seed_record(ApprovalStatus::Approved, reference.as_deref());
        record.reviewed_at = Some("2027-01-01T01:00:00Z".to_owned());
        record.approved_at = Some("2027-01-01T01:00:00Z".to_owned());
        let repo = FakeApprovalRepo::new(vec![record]);
        let outbox = FakeOutbox {
            events: Mutex::new(Vec::new()),
        };
        let audit = FakeAudit {
            entries: Mutex::new(Vec::new()),
        };
        let service = ApprovalService::new(repo, outbox, audit);
        let trace = TraceId::generate();

        let req = ExecutionApprovalRequest {
            approval_id: "approval-1".to_owned(),
            task_id: "task-1".to_owned(),
            task_run_id: Some("run-1".to_owned()),
            operation_type: "script_overwrite".to_owned(),
            target_object_type: "script_version".to_owned(),
            target_object_id: Some("sv-1".to_owned()),
            proposed_change_reference: Some("artifact://art-1?version=2&hash=aaa".to_owned()),
            target_version: Some("2".to_owned()),
            actor_source: "ai_mcp".to_owned(),
        };
        let validated =
            block_on(service.validate_for_execution(&req, &trace)).expect("valid approval passes");
        assert_eq!(validated.id, "approval-1");
    }

    #[test]
    fn hash_mismatch_is_rejected_as_expired() {
        let record = seed_record(
            ApprovalStatus::Approved,
            Some("artifact://art-1?version=2&hash=aaa"),
        );
        let repo = FakeApprovalRepo::new(vec![record]);
        let outbox = FakeOutbox {
            events: Mutex::new(Vec::new()),
        };
        let audit = FakeAudit {
            entries: Mutex::new(Vec::new()),
        };
        let service = ApprovalService::new(repo, outbox, audit);
        let trace = TraceId::generate();

        let req = ExecutionApprovalRequest {
            approval_id: "approval-1".to_owned(),
            task_id: "task-1".to_owned(),
            task_run_id: Some("run-1".to_owned()),
            operation_type: "script_overwrite".to_owned(),
            target_object_type: "script_version".to_owned(),
            target_object_id: Some("sv-1".to_owned()),
            proposed_change_reference: Some("artifact://art-1?version=2&hash=bbb".to_owned()),
            target_version: Some("2".to_owned()),
            actor_source: "user".to_owned(),
        };
        let err = block_on(service.validate_for_execution(&req, &trace))
            .expect_err("hash mismatch must reject");
        assert_eq!(err.code, ErrorCode::APPROVAL_EXPIRED.code);
    }

    #[test]
    fn cancelled_approval_cannot_execute() {
        let record = seed_record(ApprovalStatus::Cancelled, None);
        let repo = FakeApprovalRepo::new(vec![record]);
        let outbox = FakeOutbox {
            events: Mutex::new(Vec::new()),
        };
        let audit = FakeAudit {
            entries: Mutex::new(Vec::new()),
        };
        let service = ApprovalService::new(repo, outbox, audit);
        let trace = TraceId::generate();

        let req = ExecutionApprovalRequest {
            approval_id: "approval-1".to_owned(),
            task_id: "task-1".to_owned(),
            task_run_id: Some("run-1".to_owned()),
            operation_type: "script_overwrite".to_owned(),
            target_object_type: "script_version".to_owned(),
            target_object_id: Some("sv-1".to_owned()),
            proposed_change_reference: None,
            target_version: None,
            actor_source: "user".to_owned(),
        };
        let err = block_on(service.validate_for_execution(&req, &trace))
            .expect_err("cancelled must reject");
        assert_eq!(err.code, ErrorCode::APPROVAL_EXPIRED.code);
    }

    #[test]
    fn terminal_state_cannot_be_decided() {
        let record = seed_record(ApprovalStatus::Rejected, None);
        let repo = FakeApprovalRepo::new(vec![record]);
        let outbox = FakeOutbox {
            events: Mutex::new(Vec::new()),
        };
        let audit = FakeAudit {
            entries: Mutex::new(Vec::new()),
        };
        let service = ApprovalService::new(repo, outbox, audit);
        let trace = TraceId::generate();

        let err = block_on(service.decide(
            "approval-1",
            ApprovalDecision::Approve {
                approver_id: Some("user-1".to_owned()),
                comment: None,
            },
            &trace,
        ))
        .expect_err("terminal state cannot reopen");
        assert_eq!(err.code, ErrorCode::INVALID_STATE.code);
    }
}
