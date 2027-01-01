//! W3-08 Worker 运行时集成测试（临时 SQLite 库 + 全部迁移）。
//!
//! 覆盖任务卡 §6：崩溃恢复后重领、幂等提交与重放、同键异哈希冲突、
//! 可重试失败退避后终态、取消边界生效、Outbox 成功派发与失败上限、
//! 6 个 P0 工作流定义播种与运行实例生命周期。

use std::sync::Arc;
use std::sync::Mutex;

use sqlx::SqlitePool;
use uuid::Uuid;

use application::{JobService, OutboxService, StartRunInput, SubmitJobInput, WorkflowService};
use domain::repository::{BackgroundJobRecord, BackgroundJobRepository, OutboxEventRecord};
use domain::status::{BackgroundJobStatus, OutboxEventStatus, WorkflowRunStatus};
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{
    SqliteBackgroundJobRepository, SqliteIdempotencyRepository, SqliteOutboxRepository,
    SqliteWorkflowDefinitionRepository, SqliteWorkflowRunRepository,
};
use shared::error::{AppError, ErrorCode};
use shared::event::EventEnvelope;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;
use worker::{JobHandler, JobOutcome, OutboxHandler, Worker, WorkerConfig};

struct Harness {
    pool: SqlitePool,
}

async fn setup() -> Harness {
    let mut base = std::env::temp_dir();
    base.push(format!("creator-os-w3-08-worker-{}.db", Uuid::new_v4()));
    let pool = connect(base).await.expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations");
    Harness { pool }
}

struct Recorder {
    calls: Arc<Mutex<Vec<String>>>,
    fail: Option<(ErrorCode, &'static str)>,
}

impl JobHandler for Recorder {
    fn handle(&self, job: &BackgroundJobRecord) -> Result<JobOutcome, AppError> {
        self.calls.lock().expect("lock").push(job.id.clone());
        match &self.fail {
            Some((code, message)) => Err(AppError::new(*code, *message, None, TraceId::generate())),
            None => Ok(JobOutcome {
                result_json: Some(r#"{"ok":true}"#.to_owned()),
                progress: 100,
            }),
        }
    }
}

struct OutboxRecorder {
    calls: Arc<Mutex<Vec<String>>>,
    fail: bool,
}

impl OutboxHandler for OutboxRecorder {
    fn handle(&self, event: &OutboxEventRecord) -> Result<(), AppError> {
        self.calls.lock().expect("lock").push(event.id.clone());
        if self.fail {
            Err(AppError::from_code(
                ErrorCode::PROVIDER_TIMEOUT,
                TraceId::generate(),
            ))
        } else {
            Ok(())
        }
    }
}

fn submit_input(key: Option<&str>, input_json: Option<&str>) -> SubmitJobInput {
    SubmitJobInput {
        job_code: "test.echo".to_owned(),
        queue_name: None,
        idempotency_key: key.map(|k| k.to_owned()),
        max_attempts: Some(3),
        input_json: input_json.map(|v| v.to_owned()),
    }
}

#[tokio::test]
async fn job_processes_once_and_idempotent_replay_keeps_single_call() {
    let h = setup().await;
    let job_service = JobService::new(
        SqliteBackgroundJobRepository::new(h.pool.clone()),
        SqliteIdempotencyRepository::new(h.pool.clone()),
    );

    let input = submit_input(Some("k1"), Some(r#"{"v":1}"#));
    let first = job_service
        .submit(input.clone(), &TraceId::generate())
        .await
        .expect("submit");

    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut worker = Worker::new(
        SqliteBackgroundJobRepository::new(h.pool.clone()),
        SqliteOutboxRepository::new(h.pool.clone()),
        WorkerConfig::default(),
    );
    worker.register_job_handler(
        "test.echo",
        Arc::new(Recorder {
            calls: calls.clone(),
            fail: None,
        }),
    );

    let processed = worker.poll_jobs().await.expect("poll jobs");
    assert_eq!(processed, 1);
    assert_eq!(calls.lock().expect("lock").len(), 1);

    // 同键同内容重放：返回同一任务，不重复执行。
    let second = job_service
        .submit(input, &TraceId::generate())
        .await
        .expect("replay");
    assert_eq!(first.id, second.id);
    assert_eq!(calls.lock().expect("lock").len(), 1);
}

#[tokio::test]
async fn idempotency_conflict_rejects_different_request_body() {
    let h = setup().await;
    let job_service = JobService::new(
        SqliteBackgroundJobRepository::new(h.pool.clone()),
        SqliteIdempotencyRepository::new(h.pool.clone()),
    );

    job_service
        .submit(
            submit_input(Some("k2"), Some(r#"{"v":1}"#)),
            &TraceId::generate(),
        )
        .await
        .expect("first submit");

    let conflict = job_service
        .submit(
            submit_input(Some("k2"), Some(r#"{"v":2}"#)),
            &TraceId::generate(),
        )
        .await
        .expect_err("conflict expected");
    assert_eq!(conflict.code, ErrorCode::CONFLICT.code);
}

#[tokio::test]
async fn crashed_running_job_is_recovered_and_reclaimed() {
    let h = setup().await;
    let jobs = SqliteBackgroundJobRepository::new(h.pool.clone());
    let job_service = JobService::new(
        jobs.clone(),
        SqliteIdempotencyRepository::new(h.pool.clone()),
    );

    let created = job_service
        .submit(submit_input(None, Some(r#"{"v":1}"#)), &TraceId::generate())
        .await
        .expect("submit");

    // 旧 Worker 领取后崩溃：心跳停留在很久以前。
    let now = current_timestamp_iso();
    jobs.claim_next(None, "crashed", &now)
        .await
        .expect("claim")
        .expect("claimed");
    sqlx::query("UPDATE background_jobs SET heartbeat_at = ? WHERE id = ?")
        .bind("2000-01-01T00:00:00.000Z")
        .bind(&created.id)
        .execute(&h.pool)
        .await
        .expect("stale heartbeat");

    let mut worker = Worker::new(
        jobs.clone(),
        SqliteOutboxRepository::new(h.pool.clone()),
        WorkerConfig::default(),
    );
    let recovered = worker.recover_stale_jobs().await.expect("recover");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].id, created.id);

    let calls = Arc::new(Mutex::new(Vec::new()));
    worker.register_job_handler(
        "test.echo",
        Arc::new(Recorder {
            calls: calls.clone(),
            fail: None,
        }),
    );
    let processed = worker.poll_jobs().await.expect("poll");
    assert_eq!(processed, 1);
    assert_eq!(calls.lock().expect("lock").len(), 1);

    let done = jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(done.status, BackgroundJobStatus::Succeeded);
}

#[tokio::test]
async fn retryable_failure_retries_then_terminal_failed() {
    let h = setup().await;
    let jobs = SqliteBackgroundJobRepository::new(h.pool.clone());
    let job_service = JobService::new(
        jobs.clone(),
        SqliteIdempotencyRepository::new(h.pool.clone()),
    );

    let mut input = submit_input(None, Some(r#"{"v":1}"#));
    input.max_attempts = Some(2);
    let created = job_service
        .submit(input, &TraceId::generate())
        .await
        .expect("submit");

    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut worker = Worker::new(
        jobs.clone(),
        SqliteOutboxRepository::new(h.pool.clone()),
        WorkerConfig::default(),
    );
    worker.register_job_handler(
        "test.echo",
        Arc::new(Recorder {
            calls: calls.clone(),
            fail: Some((ErrorCode::DB_BUSY, "数据库繁忙")),
        }),
    );

    worker.poll_jobs().await.expect("first poll");
    let first = jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(first.status, BackgroundJobStatus::RetryScheduled);
    assert_eq!(calls.lock().expect("lock").len(), 1);

    // 清除退避等待，模拟到期后第二次领取。
    sqlx::query("UPDATE background_jobs SET next_retry_at = NULL WHERE id = ?")
        .bind(&created.id)
        .execute(&h.pool)
        .await
        .expect("clear backoff");

    worker.poll_jobs().await.expect("second poll");
    let terminal = jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(terminal.status, BackgroundJobStatus::Failed);
    assert_eq!(calls.lock().expect("lock").len(), 2);
}

#[tokio::test]
async fn non_retryable_failure_is_terminal_before_max_attempts() {
    let h = setup().await;
    let jobs = SqliteBackgroundJobRepository::new(h.pool.clone());
    let job_service = JobService::new(
        jobs.clone(),
        SqliteIdempotencyRepository::new(h.pool.clone()),
    );

    let mut input = submit_input(None, Some(r#"{"v":1}"#));
    input.max_attempts = Some(3);
    let created = job_service
        .submit(input, &TraceId::generate())
        .await
        .expect("submit");

    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut worker = Worker::new(
        jobs.clone(),
        SqliteOutboxRepository::new(h.pool.clone()),
        WorkerConfig::default(),
    );
    worker.register_job_handler(
        "test.echo",
        Arc::new(Recorder {
            calls: calls.clone(),
            fail: Some((ErrorCode::VALIDATION_FAILED, "参数不合法")),
        }),
    );

    worker.poll_jobs().await.expect("poll");
    let row = jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(row.status, BackgroundJobStatus::Failed);
    assert!(row.next_retry_at.is_none());
    assert!(row.locked_by.is_none());
    assert_eq!(calls.lock().expect("lock").len(), 1);

    // 终态后不再被领取，处理器不会第二次调用。
    worker.poll_jobs().await.expect("second poll");
    assert_eq!(calls.lock().expect("lock").len(), 1);
}

#[tokio::test]
async fn unregistered_job_handler_lands_in_terminal_failed() {
    let h = setup().await;
    let jobs = SqliteBackgroundJobRepository::new(h.pool.clone());
    let job_service = JobService::new(
        jobs.clone(),
        SqliteIdempotencyRepository::new(h.pool.clone()),
    );

    let created = job_service
        .submit(submit_input(None, None), &TraceId::generate())
        .await
        .expect("submit");

    // 注册一个空 Worker，不注册 "test.echo" 处理器。
    let worker = Worker::new(
        jobs.clone(),
        SqliteOutboxRepository::new(h.pool.clone()),
        WorkerConfig::default(),
    );
    let processed = worker.poll_jobs().await.expect("poll");
    assert_eq!(processed, 1);

    let row = jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(row.status, BackgroundJobStatus::Failed);
    assert_eq!(
        row.error_code.as_deref(),
        Some(ErrorCode::JOB_NOT_RETRYABLE.code)
    );
    assert!(row.next_retry_at.is_none());
    assert!(row.locked_by.is_none());
    assert!(jobs
        .claim_next(None, "w2", &current_timestamp_iso())
        .await
        .expect("claim")
        .is_none());
}

#[tokio::test]
async fn unregistered_outbox_event_handler_lands_in_terminal_failed() {
    let h = setup().await;
    let outbox = SqliteOutboxRepository::new(h.pool.clone());
    let outbox_service = OutboxService::new(outbox.clone());
    outbox_service
        .record(EventEnvelope::new("test.missing", "test", "e9", None))
        .await
        .expect("record");

    let worker = Worker::new(
        SqliteBackgroundJobRepository::new(h.pool.clone()),
        outbox,
        WorkerConfig::default(),
    );
    let processed = worker.poll_outbox().await.expect("poll outbox");
    assert_eq!(processed, 1);

    let row = sqlx::query_as::<_, (String,)>(
        "SELECT event_status FROM outbox_events WHERE event_type = 'test.missing'",
    )
    .fetch_one(&h.pool)
    .await
    .expect("query");
    assert_eq!(row.0, OutboxEventStatus::Failed.as_str());
}

#[tokio::test]
async fn cancel_requested_job_finishes_cancelled_without_handler() {
    let h = setup().await;
    let jobs = SqliteBackgroundJobRepository::new(h.pool.clone());
    let job_service = JobService::new(
        jobs.clone(),
        SqliteIdempotencyRepository::new(h.pool.clone()),
    );

    let created = job_service
        .submit(submit_input(None, None), &TraceId::generate())
        .await
        .expect("submit");
    job_service
        .cancel(&created.id, &TraceId::generate())
        .await
        .expect("cancel request");

    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut worker = Worker::new(
        jobs.clone(),
        SqliteOutboxRepository::new(h.pool.clone()),
        WorkerConfig::default(),
    );
    worker.register_job_handler(
        "test.echo",
        Arc::new(Recorder {
            calls: calls.clone(),
            fail: None,
        }),
    );

    worker.poll_jobs().await.expect("poll");
    assert_eq!(calls.lock().expect("lock").len(), 0);
    let cancelled = jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(cancelled.status, BackgroundJobStatus::Cancelled);
}

#[tokio::test]
async fn outbox_dispatches_published_and_fails_after_max_attempts() {
    let h = setup().await;
    let outbox = SqliteOutboxRepository::new(h.pool.clone());
    let outbox_service = OutboxService::new(outbox.clone());

    outbox_service
        .record(EventEnvelope::new(
            "test.ok",
            "test",
            "e1",
            Some(serde_json::json!({"v": 1})),
        ))
        .await
        .expect("record ok event");
    outbox_service
        .record(EventEnvelope::new("test.fail", "test", "e2", None))
        .await
        .expect("record failing event");

    let config = WorkerConfig {
        max_outbox_attempts: 1,
        ..Default::default()
    };
    let mut worker = Worker::new(
        SqliteBackgroundJobRepository::new(h.pool.clone()),
        outbox,
        config,
    );
    let ok_calls = Arc::new(Mutex::new(Vec::new()));
    let fail_calls = Arc::new(Mutex::new(Vec::new()));
    worker.register_outbox_handler(
        "test.ok",
        Arc::new(OutboxRecorder {
            calls: ok_calls.clone(),
            fail: false,
        }),
    );
    worker.register_outbox_handler(
        "test.fail",
        Arc::new(OutboxRecorder {
            calls: fail_calls.clone(),
            fail: true,
        }),
    );

    let processed = worker.poll_outbox().await.expect("poll outbox");
    assert_eq!(processed, 2);
    assert_eq!(ok_calls.lock().expect("lock").len(), 1);
    assert_eq!(fail_calls.lock().expect("lock").len(), 1);

    let statuses = sqlx::query_as::<_, (String, String)>(
        "SELECT event_type, event_status FROM outbox_events ORDER BY event_type",
    )
    .fetch_all(&h.pool)
    .await
    .expect("query statuses");
    let map: std::collections::HashMap<String, String> = statuses.into_iter().collect();
    assert_eq!(
        map.get("test.ok").map(String::as_str),
        Some(OutboxEventStatus::Published.as_str())
    );
    assert_eq!(
        map.get("test.fail").map(String::as_str),
        Some(OutboxEventStatus::Failed.as_str())
    );
}

#[tokio::test]
async fn six_p0_workflows_are_seeded_and_run_lifecycle_works() {
    let h = setup().await;
    let service = WorkflowService::new(
        SqliteWorkflowDefinitionRepository::new(h.pool.clone()),
        SqliteWorkflowRunRepository::new(h.pool.clone()),
    );
    let trace = TraceId::generate();

    let definitions = service
        .list_definitions(&trace)
        .await
        .expect("list definitions");
    let codes: Vec<&str> = definitions
        .iter()
        .map(|d| d.workflow_code.as_str())
        .collect();
    let expected = [
        "project_pipeline",
        "research_task_flow",
        "ai_task_flow",
        "asset_import_flow",
        "backup_flow",
        "data_import_flow",
    ];
    for code in expected {
        assert!(codes.contains(&code), "missing workflow: {code}");
    }
    assert_eq!(definitions.len(), 6);

    let run = service
        .start_run(
            StartRunInput {
                workflow_code: "project_pipeline".to_owned(),
                related_project_id: None,
                context_json: Some(r#"{"topic":"demo"}"#.to_owned()),
            },
            &trace,
        )
        .await
        .expect("start run");
    assert_eq!(run.status, WorkflowRunStatus::Running);

    service
        .cancel_run(&run.id, &trace)
        .await
        .expect("cancel run");
    let cancelled = service.get_run(&run.id, &trace).await.expect("get run");
    assert_eq!(cancelled.status, WorkflowRunStatus::Cancelled);
}
