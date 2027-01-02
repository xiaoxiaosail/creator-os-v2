//! 事件信封契约（docs/17 §6.1）。
//!
//! 校验统一信封 `{ event_id, event_type, event_version, occurred_at,
//! aggregate_type, aggregate_id, payload }`；长耗时标识 job_id / task_id / run_id
//! 缺省省略，携带时随信封输出。

use shared::event::EventEnvelope;

#[test]
fn envelope_core_fields_serialized() {
    let envelope = EventEnvelope::new(
        "project.stage_changed",
        "content_project",
        "project-0001",
        Some(serde_json::json!({ "stage": "overview" })),
    );

    let value = serde_json::to_value(&envelope).expect("serialize envelope");
    let obj = value.as_object().expect("envelope is object");

    assert!(obj["event_id"].is_string() && !obj["event_id"].as_str().unwrap().is_empty());
    assert_eq!(obj["event_type"], "project.stage_changed");
    assert_eq!(obj["event_version"], 1);
    assert!(obj["occurred_at"].is_string());
    assert_eq!(obj["aggregate_type"], "content_project");
    assert_eq!(obj["aggregate_id"], "project-0001");
    assert_eq!(obj["payload"], serde_json::json!({ "stage": "overview" }));
}

#[test]
fn optional_identifiers_omitted_when_absent() {
    let envelope = EventEnvelope::new("ai_task.status_changed", "ai_task", "task-0001", None);
    let value = serde_json::to_value(&envelope).expect("serialize envelope");
    let obj = value.as_object().expect("envelope is object");

    assert!(!obj.contains_key("job_id"));
    assert!(!obj.contains_key("task_id"));
    assert!(!obj.contains_key("run_id"));
    assert!(!obj.contains_key("payload"));
}

#[test]
fn long_running_identifiers_attached() {
    let envelope = EventEnvelope::new("background_job.progress", "import_job", "job-0001", None)
        .with_job_id("job-0001")
        .with_task_id("task-0001")
        .with_run_id("run-0001");

    let value = serde_json::to_value(&envelope).expect("serialize envelope");
    let obj = value.as_object().expect("envelope is object");
    assert_eq!(obj["job_id"], "job-0001");
    assert_eq!(obj["task_id"], "task-0001");
    assert_eq!(obj["run_id"], "run-0001");
}
