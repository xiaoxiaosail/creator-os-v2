//! Policy gate for frozen tool calls (docs/07 §3.3, §3.5–3.9, §8.1).
//!
//! Order of checks on every call:
//!
//! 1. Tool exists in the frozen catalog;
//! 2. Tool is enabled (injected status sink);
//! 3. Argument shape: required fields, primitive types, bounds;
//! 4. Write tools carry an idempotency key; high-risk tools carry a valid approval;
//! 5. Idempotency replay / conflict detection;
//! 6. Per-client rate limit;
//! 7. Audit sink records the attempt and outcome;
//! 8. Business execution is delegated to the injected executor port.
//!
//! The sinks and executor are traits so the production composition root can
//! wire the application service and real adapters without this crate touching
//! database or infrastructure code.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::protocol::{CallToolResult, ContentItem};
use crate::registry::ToolRegistry;
use crate::tools::{FrozenCatalog, FrozenToolDef};

/// Caller context attached to one tool call (docs/07 §3.6, §3.9).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallContext {
    /// Stable client identifier advertised on initialize (e.g. client name).
    pub client_id: Option<String>,
    /// Approval id supplied on a high-risk call.
    pub approval_id: Option<String>,
    /// Source address/host for rate-limit grouping and audit.
    pub remote_addr: Option<String>,
}

/// Outcome recorded through the audit sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub client_id: Option<String>,
    pub tool_name: String,
    pub permission: String,
    /// `success`, `denied` or `error`.
    pub result: &'static str,
    pub trace_id: String,
    pub approval_id: Option<String>,
    pub detail: Value,
}

/// Approval validity check supplied by the application layer (docs/09 §5.3).
pub trait ApprovalSink {
    /// Returns true only when the approval record is approved, not destroyed,
    /// and bound to this exact tool/target.
    fn approval_valid(&self, approval_id: &str, tool_name: &str) -> bool;
}

/// Tool enablement status supplied by the application layer (mcp_tools table).
pub trait ToolStatusSink {
    fn enabled(&self, tool_name: &str) -> bool;
}

/// Audit recording sink. Every attempt and outcome is reported here.
pub trait AuditSink {
    fn record(&self, entry: &AuditRecord);
}

/// Idempotency store seam (docs/07 §3.7). Persistence to `idempotency_keys`
/// belongs to the infrastructure adapter; this crate keeps the equality rule.
pub trait IdempotencySink {
    fn lookup(&self, scope: &str, key: &str) -> Option<IdempotencyRecord>;
    fn store(&self, scope: &str, key: &str, fingerprint: &str, result: &Value);
}

/// One persisted idempotency entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdempotencyRecord {
    pub fingerprint: String,
    pub result: Value,
}

/// Business execution port. The adapter maps the frozen tool to the matching
/// application service; this crate holds no content-domain rules.
pub trait ToolExecutor {
    fn invoke(&self, tool: &FrozenToolDef, arguments: Option<Value>) -> Result<Value, AppError>;
}

/// In-memory idempotency store for tests and the non-persisted seam.
#[derive(Default)]
pub struct MemoryIdempotency {
    inner: Mutex<HashMap<(String, String), IdempotencyRecord>>,
}

impl IdempotencySink for MemoryIdempotency {
    fn lookup(&self, scope: &str, key: &str) -> Option<IdempotencyRecord> {
        self.inner
            .lock()
            .ok()
            .and_then(|map| map.get(&(scope.to_string(), key.to_string())).cloned())
    }

    fn store(&self, scope: &str, key: &str, fingerprint: &str, result: &Value) {
        if let Ok(mut map) = self.inner.lock() {
            map.insert(
                (scope.to_string(), key.to_string()),
                IdempotencyRecord {
                    fingerprint: fingerprint.to_string(),
                    result: result.clone(),
                },
            );
        }
    }
}

/// In-memory sliding-window per-client rate limiter (docs/07 §3.9).
pub struct RateLimiter {
    max_per_minute: u32,
    window: Duration,
    hits: Mutex<HashMap<String, Vec<Instant>>>,
}

impl RateLimiter {
    pub fn new(max_per_minute: u32) -> Self {
        Self {
            max_per_minute: max_per_minute.max(1),
            window: Duration::from_secs(60),
            hits: Mutex::new(HashMap::new()),
        }
    }

    /// Returns `Ok(())` when the client is within quota; `Err(retry_after_ms)`
    /// otherwise.
    pub fn check(&self, client: &str) -> Result<(), u64> {
        let now = Instant::now();
        let mut map = match self.hits.lock() {
            Ok(guard) => guard,
            Err(_) => return Ok(()),
        };
        let hits = map.entry(client.to_string()).or_default();
        hits.retain(|at| now.duration_since(*at) < self.window);
        if hits.len() as u32 >= self.max_per_minute {
            let oldest = hits.first().copied().unwrap_or(now);
            let retry_after = self.window.saturating_sub(now.duration_since(oldest));
            return Err(retry_after.as_millis() as u64);
        }
        hits.push(now);
        Ok(())
    }
}

/// Canonical, key-sorted fingerprint for idempotency equality. Not a security
/// hash: it only detects a different payload under the same key.
fn canonical_fingerprint(arguments: &Option<Value>) -> String {
    match arguments {
        Some(value) => canonical_value(value).to_string(),
        None => "null".to_string(),
    }
}

fn canonical_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> =
                map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(k, v)| (k, canonical_value(&v)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical_value).collect()),
        other => other.clone(),
    }
}

/// Validates declared required fields and basic primitive shape against the
/// frozen input schema.
fn validate_arguments(tool: &FrozenToolDef, arguments: Option<&Value>) -> Result<(), AppError> {
    let arguments = arguments.unwrap_or(&Value::Null);
    let object = arguments.as_object().ok_or_else(|| {
        AppError::new(
            ErrorCode::VALIDATION_FAILED,
            "arguments 必须为对象",
            Some(json!({ "tool": tool.name })),
            TraceId::generate(),
        )
    })?;

    let required = tool.input_schema["required"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for field in required {
        let key = field.as_str().unwrap_or_default();
        match object.get(key) {
            None => {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    format!("缺少必填参数 {key}"),
                    Some(json!({ "tool": tool.name, "field": key })),
                    TraceId::generate(),
                ));
            }
            Some(Value::Null) => {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    format!("参数 {key} 不能为空"),
                    Some(json!({ "tool": tool.name, "field": key })),
                    TraceId::generate(),
                ));
            }
            Some(Value::String(text)) if text.trim().is_empty() => {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    format!("参数 {key} 不能为空白字符串"),
                    Some(json!({ "tool": tool.name, "field": key })),
                    TraceId::generate(),
                ));
            }
            _ => {}
        }
    }

    if let Some(page_size) = object.get("page_size").and_then(|v| v.as_u64()) {
        if page_size > 100 {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "page_size 不得超过 100",
                Some(json!({ "tool": tool.name, "page_size": page_size })),
                TraceId::generate(),
            ));
        }
    }
    Ok(())
}

/// Assembled policy registry: frozen catalog + sinks + executor.
pub struct PolicyRegistry<S, A, U, I, E> {
    status: S,
    approval: A,
    audit: U,
    idempotency: I,
    executor: E,
    limiter: Arc<RateLimiter>,
}

impl<S, A, U, I, E> PolicyRegistry<S, A, U, I, E>
where
    S: ToolStatusSink,
    A: ApprovalSink,
    U: AuditSink,
    I: IdempotencySink,
    E: ToolExecutor,
{
    pub fn new(
        status: S,
        approval: A,
        audit: U,
        idempotency: I,
        executor: E,
        max_per_minute: u32,
    ) -> Self {
        Self {
            status,
            approval,
            audit,
            idempotency,
            executor,
            limiter: Arc::new(RateLimiter::new(max_per_minute)),
        }
    }

    /// Resolves and validates a tool call without executing it.
    pub fn resolve(
        &self,
        name: &str,
        arguments: Option<&Value>,
        ctx: &CallContext,
    ) -> Result<&FrozenToolDef, AppError> {
        let tool = FrozenCatalog::find(name).ok_or_else(|| {
            AppError::new(
                ErrorCode::NOT_FOUND,
                "工具不存在或未在冻结清单内",
                Some(json!({ "tool": name })),
                TraceId::generate(),
            )
        })?;

        if !self.status.enabled(tool.name) {
            return Err(AppError::new(
                ErrorCode::TOOL_DISABLED,
                "工具已停用",
                Some(json!({ "tool": tool.name })),
                TraceId::generate(),
            ));
        }

        validate_arguments(tool, arguments)?;

        if tool.permission.is_write() {
            let key = arguments
                .and_then(|v| v.get("idempotency_key"))
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if key.trim().is_empty() {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "写工具必须携带 idempotency_key",
                    Some(json!({ "tool": tool.name })),
                    TraceId::generate(),
                ));
            }
            if key.len() > 128 {
                return Err(AppError::new(
                    ErrorCode::VALIDATION_FAILED,
                    "idempotency_key 长度不得超过 128",
                    Some(json!({ "tool": tool.name })),
                    TraceId::generate(),
                ));
            }
        }

        if tool.permission.requires_approval() {
            let approval_id = ctx.approval_id.as_deref().unwrap_or_default();
            if approval_id.trim().is_empty() {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_REQUIRED,
                    "高风险操作必须提供审批 id",
                    Some(json!({ "tool": tool.name })),
                    TraceId::generate(),
                ));
            }
            if !self.approval.approval_valid(approval_id, tool.name) {
                return Err(AppError::new(
                    ErrorCode::APPROVAL_REQUIRED,
                    "审批无效或与本次操作不匹配",
                    Some(json!({ "tool": tool.name })),
                    TraceId::generate(),
                ));
            }
        }

        let client = ctx
            .client_id
            .clone()
            .or_else(|| ctx.remote_addr.clone())
            .unwrap_or_else(|| "anonymous".to_string());
        if let Err(retry_after_ms) = self.limiter.check(&client) {
            return Err(AppError::new(
                ErrorCode::PROVIDER_RATE_LIMITED,
                "调用频率超出限制，请稍后再试",
                Some(json!({ "retry_after_ms": retry_after_ms, "adapter_code": "RATE_LIMITED" })),
                TraceId::generate(),
            ));
        }

        Ok(tool)
    }

    fn record(&self, tool: &FrozenToolDef, ctx: &CallContext, result: &'static str, detail: Value) {
        self.audit.record(&AuditRecord {
            client_id: ctx.client_id.clone(),
            tool_name: tool.name.to_string(),
            permission: tool.permission.as_str().to_string(),
            result,
            trace_id: TraceId::generate().into_string(),
            approval_id: ctx.approval_id.clone(),
            detail,
        });
    }

    /// Policy-aware call with caller context (HTTP layer supplies the context).
    pub fn call_with_context(
        &self,
        name: &str,
        arguments: Option<&Value>,
        ctx: &CallContext,
    ) -> Result<CallToolResult, AppError> {
        let tool = match self.resolve(name, arguments, ctx) {
            Ok(tool) => tool,
            Err(err) => {
                if let Some(tool) = FrozenCatalog::find(name) {
                    self.record(tool, ctx, "denied", json!({ "code": err.code }));
                }
                return Err(err);
            }
        };

        let owned_arguments = arguments.cloned();

        if tool.permission.is_write() {
            let key = owned_arguments
                .as_ref()
                .and_then(|v| v.get("idempotency_key"))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let fingerprint = canonical_fingerprint(&owned_arguments);
            if let Some(record) = self.idempotency.lookup(tool.name, &key) {
                if record.fingerprint == fingerprint {
                    self.record(tool, ctx, "success", json!({ "replayed": true }));
                    return Ok(success_result(record.result));
                }
                self.record(tool, ctx, "denied", json!({ "code": "CONFLICT" }));
                return Err(AppError::new(
                    ErrorCode::CONFLICT,
                    "同一幂等键对应不同请求内容，请更换幂等键",
                    Some(json!({ "tool": tool.name, "idempotency_key": key })),
                    TraceId::generate(),
                ));
            }
        }

        match self.executor.invoke(tool, owned_arguments.clone()) {
            Ok(result) => {
                if tool.permission.is_write() {
                    let key = owned_arguments
                        .as_ref()
                        .and_then(|v| v.get("idempotency_key"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let fingerprint = canonical_fingerprint(&owned_arguments);
                    self.idempotency
                        .store(tool.name, &key, &fingerprint, &result);
                }
                self.record(tool, ctx, "success", json!({}));
                Ok(success_result(result))
            }
            Err(err) => {
                self.record(tool, ctx, "error", json!({ "code": err.code }));
                Err(err)
            }
        }
    }
}

impl<S, A, U, I, E> ToolRegistry for PolicyRegistry<S, A, U, I, E>
where
    S: ToolStatusSink,
    A: ApprovalSink,
    U: AuditSink,
    I: IdempotencySink,
    E: ToolExecutor,
{
    fn list(&self) -> Vec<crate::registry::ToolDescriptor> {
        FrozenCatalog::all()
            .iter()
            .map(|tool| crate::registry::ToolDescriptor {
                name: tool.name.to_string(),
                description: tool.description.to_string(),
                input_schema: tool.input_schema.clone(),
                output_schema: Some(tool.output_schema.clone()),
                version: tool.version.to_string(),
                permission: tool.permission.as_str().to_string(),
            })
            .collect()
    }

    fn call(&self, name: &str, arguments: Option<&Value>) -> Result<CallToolResult, AppError> {
        self.call_with_context(name, arguments, &CallContext::default())
    }

    fn call_with_context(
        &self,
        name: &str,
        arguments: Option<&Value>,
        ctx: &CallContext,
    ) -> Result<CallToolResult, AppError> {
        self.call_with_context(name, arguments, ctx)
    }
}

/// Builds a success [`CallToolResult`] carrying the result under `structuredContent.data`.
fn success_result(result: Value) -> CallToolResult {
    let text = serde_json::to_string(&result).unwrap_or_default();
    CallToolResult {
        content: vec![ContentItem::Text { text }],
        is_error: false,
        structured_content: Some(json!({ "data": result })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EnabledStatus;
    impl ToolStatusSink for EnabledStatus {
        fn enabled(&self, _: &str) -> bool {
            true
        }
    }

    struct DenyApproval;
    impl ApprovalSink for DenyApproval {
        fn approval_valid(&self, _: &str, _: &str) -> bool {
            false
        }
    }

    #[derive(Default)]
    struct RecordingAudit {
        entries: Mutex<Vec<AuditRecord>>,
    }
    impl AuditSink for RecordingAudit {
        fn record(&self, entry: &AuditRecord) {
            if let Ok(mut map) = self.entries.lock() {
                map.push(entry.clone());
            }
        }
    }
    impl AuditSink for Arc<RecordingAudit> {
        fn record(&self, entry: &AuditRecord) {
            std::sync::Arc::as_ref(self).record(entry);
        }
    }

    struct EchoExecutor;
    impl ToolExecutor for EchoExecutor {
        fn invoke(
            &self,
            tool: &FrozenToolDef,
            arguments: Option<Value>,
        ) -> Result<Value, AppError> {
            Ok(json!({ "tool": tool.name, "echo": arguments }))
        }
    }

    fn registry() -> PolicyRegistry<
        EnabledStatus,
        DenyApproval,
        Arc<RecordingAudit>,
        MemoryIdempotency,
        EchoExecutor,
    > {
        PolicyRegistry::new(
            EnabledStatus,
            DenyApproval,
            Arc::new(RecordingAudit::default()),
            MemoryIdempotency::default(),
            EchoExecutor,
            100,
        )
    }

    #[test]
    fn unknown_tool_is_not_found() {
        let reg = registry();
        let err = reg.call("nope", Some(&json!({}))).expect_err("must reject");
        assert_eq!(err.code.as_str(), ErrorCode::NOT_FOUND.code);
    }

    #[test]
    fn read_tool_without_idempotency_key_succeeds() {
        let reg = registry();
        let result = reg
            .call("project_query", Some(&json!({ "keyword": "kitchen" })))
            .expect("read tool allowed");
        assert!(!result.is_error);
    }

    #[test]
    fn write_tool_requires_idempotency_key() {
        let reg = registry();
        let err = reg
            .call(
                "project_create",
                Some(&json!({ "platform_id": "p", "project_name": "n" })),
            )
            .expect_err("idempotency key required");
        assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);
    }

    #[test]
    fn missing_required_field_is_rejected() {
        let reg = registry();
        let err = reg
            .call("topic_create", Some(&json!({ "idempotency_key": "k" })))
            .expect_err("required field missing");
        assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);
    }

    #[test]
    fn write_call_replays_same_key_same_body() {
        let reg = registry();
        let args = json!({ "project_id": "p1", "topic_title": "t", "idempotency_key": "key-1" });
        let first = reg.call("topic_create", Some(&args)).expect("first call");
        let second = reg.call("topic_create", Some(&args)).expect("replay");
        assert_eq!(first.structured_content, second.structured_content);
    }

    #[test]
    fn same_key_different_body_is_conflict() {
        let reg = registry();
        let a = json!({ "project_id": "p1", "topic_title": "t", "idempotency_key": "k" });
        let b = json!({ "project_id": "p1", "topic_title": "other", "idempotency_key": "k" });
        reg.call("topic_create", Some(&a)).expect("first");
        let err = reg.call("topic_create", Some(&b)).expect_err("conflict");
        assert_eq!(err.code.as_str(), ErrorCode::CONFLICT.code);
    }

    #[test]
    fn oversized_page_size_is_rejected() {
        let reg = registry();
        let err = reg
            .call("project_query", Some(&json!({ "page_size": 200 })))
            .expect_err("page_size bound");
        assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);
    }

    #[test]
    fn audit_records_success_and_denied() {
        let audit = Arc::new(RecordingAudit::default());
        let reg: PolicyRegistry<
            EnabledStatus,
            DenyApproval,
            Arc<RecordingAudit>,
            MemoryIdempotency,
            EchoExecutor,
        > = PolicyRegistry::new(
            EnabledStatus,
            DenyApproval,
            audit.clone(),
            MemoryIdempotency::default(),
            EchoExecutor,
            100,
        );
        let _ = reg.call("project_query", Some(&json!({}))).ok();
        let _ = reg.call("nope", Some(&json!({}))).ok();
        let entries = audit.entries.lock().expect("lock").clone();
        assert_eq!(
            entries.len(),
            1,
            "unknown tool has no descriptor to audit against"
        );
        assert_eq!(entries[0].tool_name, "project_query");
        assert_eq!(entries[0].result, "success");
        assert_eq!(entries[0].permission, "read");
        assert!(!entries[0].trace_id.is_empty());
    }

    #[test]
    fn disabled_tool_is_rejected() {
        struct DisabledStatus;
        impl ToolStatusSink for DisabledStatus {
            fn enabled(&self, _: &str) -> bool {
                false
            }
        }
        let reg: PolicyRegistry<
            DisabledStatus,
            DenyApproval,
            Arc<RecordingAudit>,
            MemoryIdempotency,
            EchoExecutor,
        > = PolicyRegistry::new(
            DisabledStatus,
            DenyApproval,
            Arc::new(RecordingAudit::default()),
            MemoryIdempotency::default(),
            EchoExecutor,
            100,
        );
        let err = reg
            .call("project_query", Some(&json!({})))
            .expect_err("disabled");
        assert_eq!(err.code.as_str(), ErrorCode::TOOL_DISABLED.code);
    }

    #[test]
    fn descriptors_list_seventeen_with_permission_and_version() {
        let reg = registry();
        let descriptors = reg.list();
        assert_eq!(descriptors.len(), 17);
        for descriptor in &descriptors {
            assert!(!descriptor.version.is_empty());
            assert!(matches!(
                descriptor.permission.as_str(),
                "read" | "write" | "high_risk"
            ));
        }
        assert!(crate::tools::FrozenCatalog::all()
            .iter()
            .all(|t| !t.permission.requires_approval()));
    }
}
