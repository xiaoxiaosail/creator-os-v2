//! MCP 工具调用的应用层权限与审计服务（docs/07 §3.6, §3.9; docs/09 §5.3）。
//!
//! 本服务只做两件应用层职责：
//!
//! - 把一次 MCP 工具调用装配成追加写审计记录（actor_source = `ai_mcp`），
//!   经 domain [`AuditPort`] 落库；
//! - 校验高风险操作携带的执行前审批是否有效：存在、`approved`、未销毁、
//!   且与本次操作类型 / 目标对象绑定一致。
//!
//! 工具名到具体业务用例的映射、参数业务规则不属于本服务；MCP 协议帧、
//! 冻结清单与策略门禁在 `mcp-server` 适配器层。

use domain::port::AuditPort;
use domain::repository::AiApprovalRepository;
use domain::status::ApprovalStatus;
use serde_json::Value;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

/// 一次 MCP 工具调用的审计输入。
#[derive(Debug, Clone)]
pub struct McpToolCallAudit {
    pub tool_name: String,
    pub permission: String,
    pub client_id: Option<String>,
    pub operation_status: OperationStatus,
    pub result_code: Option<String>,
    pub target_object_type: Option<String>,
    pub target_object_id: Option<String>,
    pub trace_id: Option<String>,
    pub snapshot: Option<Value>,
}

/// MCP 调用审计写入服务。
pub struct McpAuditService<P> {
    port: P,
}

impl<P: AuditPort> McpAuditService<P> {
    pub fn new(port: P) -> Self {
        Self { port }
    }

    /// 装配并写入一条工具调用审计记录。
    pub fn record_tool_call(&self, input: McpToolCallAudit) -> Result<(), AppError> {
        let mut entry = AuditEntry::new(
            ActorType::Ai,
            format!("mcp.tool.{}", input.tool_name),
            "mcp_tool",
            input.operation_status,
            None,
            input.snapshot,
        );
        entry.actor_id = input.client_id.clone();
        entry.actor_source = Some("ai_mcp".to_string());
        entry.resource_type = "mcp_tool".to_string();
        entry.resource_id = Some(input.tool_name.clone());
        entry.result_code = input.result_code;
        entry.correlation_id = input.trace_id.clone();
        entry.trace_id = input.trace_id;
        entry.reason = input
            .target_object_type
            .map(|target_type| match input.target_object_id {
                Some(target_id) => format!("{target_type}:{target_id}"),
                None => target_type,
            });
        self.port.record(entry)
    }
}

/// MCP 高风险操作审批校验服务。
pub struct McpApprovalService<A> {
    approvals: A,
}

impl<A: AiApprovalRepository> McpApprovalService<A> {
    pub fn new(approvals: A) -> Self {
        Self { approvals }
    }

    /// 校验审批记录对本次操作有效（docs/09 §5.3）：
    ///
    /// - 记录存在；
    /// - 状态为 `approved`；未被销毁（`destroyed_at` 为空）；
    /// - 操作类型、目标对象类型与目标 ID 与本次请求绑定一致。
    pub async fn ensure_valid(
        &self,
        approval_id: &str,
        operation_type: &str,
        target_object_type: &str,
        target_object_id: Option<&str>,
    ) -> Result<domain::repository::AiApprovalRecord, AppError> {
        let record = self
            .approvals
            .find_by_id(approval_id)
            .await?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::APPROVAL_REQUIRED,
                    "审批记录不存在",
                    Some(serde_json::json!({ "approval_id": approval_id })),
                    TraceId::generate(),
                )
            })?;

        if record.destroyed_at.is_some() {
            return Err(AppError::new(
                ErrorCode::APPROVAL_EXPIRED,
                "审批已被自动销毁",
                Some(serde_json::json!({ "approval_id": approval_id })),
                TraceId::generate(),
            ));
        }

        if record.status != ApprovalStatus::Approved {
            return Err(AppError::new(
                ErrorCode::APPROVAL_REQUIRED,
                "审批尚未通过或已失效",
                Some(serde_json::json!({
                    "approval_id": approval_id,
                    "status": record.status.as_str()
                })),
                TraceId::generate(),
            ));
        }

        let binding_matches = record.operation_type == operation_type
            && record.target_object_type == target_object_type
            && record.target_object_id.as_deref() == target_object_id;
        if !binding_matches {
            return Err(AppError::new(
                ErrorCode::APPROVAL_REQUIRED,
                "审批绑定的操作与目标对象与本次请求不一致",
                Some(serde_json::json!({ "approval_id": approval_id })),
                TraceId::generate(),
            ));
        }

        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::repository::{AiApprovalRecord, NewAiApproval};
    use domain::status::ApprovalStatus;
    use shared::audit::OperationStatus;
    use shared::error::ErrorCode;
    use std::task::{Context, Poll, Waker};

    /// 同步轮询一个已就绪的测试 future（fake 仓储仅操作 std 集合，无真实 I/O；
    /// application 层不引入 tokio 运行时，与账号/项目服务测试口径一致）。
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

    struct FakeAuditPort {
        entries: std::sync::Mutex<Vec<AuditEntry>>,
    }

    impl AuditPort for &FakeAuditPort {
        fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
            self.entries.lock().expect("lock").push(entry);
            Ok(())
        }
    }

    #[test]
    fn audit_entry_carries_mcp_actor_source_and_result() {
        let port = FakeAuditPort {
            entries: std::sync::Mutex::new(Vec::new()),
        };
        let service = McpAuditService::new(&port);
        service
            .record_tool_call(McpToolCallAudit {
                tool_name: "project_create".to_string(),
                permission: "write".to_string(),
                client_id: Some("doubao".to_string()),
                operation_status: OperationStatus::Success,
                result_code: Some("OK".to_string()),
                target_object_type: Some("content_project".to_string()),
                target_object_id: Some("p1".to_string()),
                trace_id: Some("trace-1".to_string()),
                snapshot: Some(serde_json::json!({ "name": "n" })),
            })
            .expect("audit written");
        let entries = port.entries.lock().expect("lock").clone();
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(entry.action_type, "mcp.tool.project_create");
        assert_eq!(entry.actor_source.as_deref(), Some("ai_mcp"));
        assert_eq!(entry.result_code.as_deref(), Some("OK"));
        assert_eq!(entry.operation_status, OperationStatus::Success);
    }

    struct FakeApprovalRepo {
        records: Vec<AiApprovalRecord>,
    }

    impl AiApprovalRepository for FakeApprovalRepo {
        async fn create(&self, _new: NewAiApproval) -> Result<AiApprovalRecord, AppError> {
            Err(AppError::from_code(
                ErrorCode::INTERNAL_ERROR,
                TraceId::generate(),
            ))
        }

        async fn find_by_id(&self, id: &str) -> Result<Option<AiApprovalRecord>, AppError> {
            Ok(self.records.iter().find(|r| r.id == id).cloned())
        }

        async fn list(
            &self,
            _query: &domain::repository::ApprovalListQuery,
        ) -> Result<Vec<AiApprovalRecord>, AppError> {
            Ok(Vec::new())
        }

        async fn mark_approved(
            &self,
            _id: &str,
            _approver_id: &str,
            _comment: Option<&str>,
            _reviewed_at: &str,
            _approved_at: &str,
        ) -> Result<bool, AppError> {
            Ok(false)
        }

        async fn mark_rejected(
            &self,
            _id: &str,
            _comment: &str,
            _reviewed_at: &str,
        ) -> Result<bool, AppError> {
            Ok(false)
        }

        async fn mark_cancelled(&self, _id: &str) -> Result<bool, AppError> {
            Ok(false)
        }

        async fn mark_expired(&self, _id: &str) -> Result<bool, AppError> {
            Ok(false)
        }

        async fn destroy(&self, _id: &str, _destroyed_at: &str) -> Result<bool, AppError> {
            Ok(false)
        }

        async fn list_due_destruction(
            &self,
            _today_date: &str,
        ) -> Result<Vec<AiApprovalRecord>, AppError> {
            Ok(Vec::new())
        }
    }

    fn approved_record(
        id: &str,
        operation_type: &str,
        target_type: &str,
        target_id: Option<&str>,
    ) -> AiApprovalRecord {
        AiApprovalRecord {
            id: id.to_string(),
            task_id: "task-1".to_string(),
            task_run_id: None,
            operation_type: operation_type.to_string(),
            target_object_type: target_type.to_string(),
            target_object_id: target_id.map(str::to_string),
            proposed_change_reference: Some("ref".to_string()),
            status: ApprovalStatus::Approved,
            approver_id: Some("user-1".to_string()),
            approval_comment: None,
            approval_date: "2027-01-01".to_string(),
            reviewed_at: Some("2027-01-01T01:00:00Z".to_string()),
            approved_at: Some("2027-01-01T01:00:00Z".to_string()),
            destroyed_at: None,
            created_at: "2027-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn approval_missing_is_rejected() {
        let repo = FakeApprovalRepo {
            records: Vec::new(),
        };
        let service = McpApprovalService::new(repo);
        let err =
            block_on(service.ensure_valid("a-1", "publish_record", "content_project", Some("p1")))
                .expect_err("missing approval");
        assert_eq!(err.code.as_str(), ErrorCode::APPROVAL_REQUIRED.code);
    }

    #[test]
    fn approved_binding_matches_is_accepted() {
        let record = approved_record("a-1", "publish_record", "content_project", Some("p1"));
        let repo = FakeApprovalRepo {
            records: vec![record],
        };
        let service = McpApprovalService::new(repo);
        let result =
            block_on(service.ensure_valid("a-1", "publish_record", "content_project", Some("p1")))
                .expect("valid approval");
        assert_eq!(result.id, "a-1");
    }

    #[test]
    fn binding_mismatch_is_rejected() {
        let record = approved_record("a-1", "publish_record", "content_project", Some("p1"));
        let repo = FakeApprovalRepo {
            records: vec![record],
        };
        let service = McpApprovalService::new(repo);
        let err =
            block_on(service.ensure_valid("a-1", "script_save", "content_project", Some("p1")))
                .expect_err("mismatched operation");
        assert_eq!(err.code.as_str(), ErrorCode::APPROVAL_REQUIRED.code);
    }

    #[test]
    fn destroyed_approval_is_expired() {
        let mut record = approved_record("a-1", "publish_record", "content_project", Some("p1"));
        record.destroyed_at = Some("2027-01-09T00:00:00Z".to_string());
        let repo = FakeApprovalRepo {
            records: vec![record],
        };
        let service = McpApprovalService::new(repo);
        let err =
            block_on(service.ensure_valid("a-1", "publish_record", "content_project", Some("p1")))
                .expect_err("destroyed");
        assert_eq!(err.code.as_str(), ErrorCode::APPROVAL_EXPIRED.code);
    }
}
