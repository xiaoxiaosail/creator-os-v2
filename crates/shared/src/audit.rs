//! Audit record contract aligned to the `audit_logs` table (docs/04 §5.14, V1.2.8;
//! docs/16 §9.1). Audit entries are append-only; before/after snapshots are redacted
//! before persistence.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::redact::redact_json;

/// Who performed the action (maps to `actor_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    User,
    System,
    Ai,
}

impl ActorType {
    /// Persisted/serialized value for the `actor_type` column.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::System => "system",
            Self::Ai => "ai",
        }
    }
}

/// Outcome of the audited operation (maps to `operation_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Success,
    Failure,
    Denied,
}

impl OperationStatus {
    /// Persisted/serialized value for the `operation_status` column.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Denied => "denied",
        }
    }
}

/// One append-only audit record. `created_at` is stamped by the persistence layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AuditEntry {
    pub actor_type: ActorType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_id: Option<String>,
    /// Action type, e.g. `project.update`, `credential.set`, `backup.run`.
    pub action_type: String,
    /// Resource type, e.g. `content_project`, `credential`, `backup_record`.
    pub resource_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Unknown)]
    pub before_snapshot: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Unknown)]
    pub after_snapshot: Option<serde_json::Value>,
    pub operation_status: OperationStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
}

impl AuditEntry {
    /// Builds an entry and redacts secrets from both snapshots.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        actor_type: ActorType,
        action_type: impl Into<String>,
        resource_type: impl Into<String>,
        operation_status: OperationStatus,
        before_snapshot: Option<serde_json::Value>,
        after_snapshot: Option<serde_json::Value>,
    ) -> Self {
        Self {
            actor_type,
            actor_id: None,
            action_type: action_type.into(),
            resource_type: resource_type.into(),
            resource_id: None,
            before_snapshot: before_snapshot.map(|v| redact_json(&v)),
            after_snapshot: after_snapshot.map(|v| redact_json(&v)),
            operation_status,
            correlation_id: None,
            request_id: None,
            actor_source: None,
            reason: None,
            result_code: None,
            trace_id: None,
        }
    }

    pub fn with_actor_id(mut self, actor_id: impl Into<String>) -> Self {
        self.actor_id = Some(actor_id.into());
        self
    }

    pub fn with_resource_id(mut self, resource_id: impl Into<String>) -> Self {
        self.resource_id = Some(resource_id.into());
        self
    }

    pub fn with_correlation(
        mut self,
        correlation_id: impl Into<String>,
        request_id: impl Into<String>,
    ) -> Self {
        self.correlation_id = Some(correlation_id.into());
        self.request_id = Some(request_id.into());
        self
    }

    pub fn with_actor_source(mut self, actor_source: impl Into<String>) -> Self {
        self.actor_source = Some(actor_source.into());
        self
    }

    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    pub fn with_result_code(mut self, result_code: impl Into<String>) -> Self {
        self.result_code = Some(result_code.into());
        self
    }

    pub fn with_trace_id(mut self, trace_id: impl Into<String>) -> Self {
        self.trace_id = Some(trace_id.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_are_redacted() {
        let entry = AuditEntry::new(
            ActorType::User,
            "credential.set",
            "credential",
            OperationStatus::Success,
            None,
            Some(serde_json::json!({
                "provider": "openai",
                "api_key": "sk-forged-redaction-check"
            })),
        );
        let after = entry.after_snapshot.expect("after snapshot");
        assert_eq!(
            after["api_key"],
            serde_json::Value::String("<redacted>".to_string())
        );
        assert_eq!(
            after["provider"],
            serde_json::Value::String("openai".to_string())
        );
    }

    #[test]
    fn round_trip_serde_with_optional_fields_omitted() {
        let entry = AuditEntry::new(
            ActorType::System,
            "backup.run",
            "backup_record",
            OperationStatus::Failure,
            None,
            None,
        )
        .with_trace_id("trace-001");
        let value = serde_json::to_value(&entry).expect("serialize");
        assert!(value.get("actor_id").is_none());
        assert!(value.get("before_snapshot").is_none());
        assert_eq!(value["trace_id"], serde_json::Value::from("trace-001"));
        let restored: AuditEntry = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored, entry);
    }
}
