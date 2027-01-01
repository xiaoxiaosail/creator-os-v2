//! Domain event envelope pushed over the Tauri event channel (docs/17 §6.1, §7).
//!
//! The envelope maps to the `outbox_events` table (docs/04 V1.2.8): `event_id` → `id`,
//! `event_type`, `event_version`, `occurred_at` → `created_at`, `aggregate_type`,
//! `aggregate_id`, `payload` → `payload_json`. Long-running operations carry the matching
//! `job_id` / `task_id` / `run_id` identifier; the rest stay omitted.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::id::new_uuid;
use crate::time::current_timestamp_iso;

/// Unified domain event envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct EventEnvelope {
    /// Unique event ID; consumers dedupe by it (at-least-once delivery, docs/17 §6.3).
    pub event_id: String,
    /// Dot-separated event type, e.g. `project.stage_changed`.
    pub event_type: String,
    /// Schema version; incompatible changes bump this (docs/17 §8.1).
    pub event_version: u32,
    /// RFC 3339 UTC timestamp when the event occurred.
    pub occurred_at: String,
    /// Aggregate the event belongs to, e.g. `content_project`.
    pub aggregate_type: String,
    pub aggregate_id: String,
    /// Minimal event payload; large objects are referenced by ID only.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = specta_typescript::Unknown)]
    pub payload: Option<serde_json::Value>,
    /// Background job identifier, when the event originates from a queued job.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    /// AI / research / scoring task identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// Scoring / prediction / workflow run identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}

impl EventEnvelope {
    /// Creates a new envelope with a generated event ID and current UTC timestamp.
    pub fn new(
        event_type: impl Into<String>,
        aggregate_type: impl Into<String>,
        aggregate_id: impl Into<String>,
        payload: Option<serde_json::Value>,
    ) -> Self {
        Self {
            event_id: new_uuid(),
            event_type: event_type.into(),
            event_version: 1,
            occurred_at: current_timestamp_iso(),
            aggregate_type: aggregate_type.into(),
            aggregate_id: aggregate_id.into(),
            payload,
            job_id: None,
            task_id: None,
            run_id: None,
        }
    }

    /// Attaches a long-running job identifier.
    pub fn with_job_id(mut self, job_id: impl Into<String>) -> Self {
        self.job_id = Some(job_id.into());
        self
    }

    /// Attaches a task identifier.
    pub fn with_task_id(mut self, task_id: impl Into<String>) -> Self {
        self.task_id = Some(task_id.into());
        self
    }

    /// Attaches a run identifier.
    pub fn with_run_id(mut self, run_id: impl Into<String>) -> Self {
        self.run_id = Some(run_id.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_serde() {
        let envelope = EventEnvelope::new(
            "project.stage_changed",
            "content_project",
            "9b1b-0001",
            Some(serde_json::json!({ "stage": "research" })),
        )
        .with_job_id("job-001");

        let value = serde_json::to_value(&envelope).expect("serialize");
        assert_eq!(value["event_type"], "project.stage_changed");
        assert_eq!(value["event_version"], 1);
        assert!(value["occurred_at"].as_str().unwrap().ends_with('Z'));
        assert_eq!(value["job_id"], serde_json::Value::from("job-001"));
        assert!(value.get("task_id").is_none());
        assert!(value.get("run_id").is_none());

        let restored: EventEnvelope = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored, envelope);
    }

    #[test]
    fn optional_task_and_run_ids_are_omitted_when_absent() {
        let envelope = EventEnvelope::new("ai_task.completed", "ai_task", "task-001", None)
            .with_task_id("task-001")
            .with_run_id("run-009");
        let value = serde_json::to_value(&envelope).expect("serialize");
        assert!(value.get("job_id").is_none());
        assert_eq!(value["task_id"], serde_json::Value::from("task-001"));
        assert_eq!(value["run_id"], serde_json::Value::from("run-009"));
    }
}
