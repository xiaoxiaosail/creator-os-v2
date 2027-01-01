//! W3-08 后台任务 / Outbox / 幂等键仓储集成测试（临时 SQLite 库 + 全部迁移）。
//!
//! 覆盖任务卡 §6：任务领取原子性、心跳、失败重试与终态、崩溃恢复重领、取消、
//! 幂等键重放/冲突、Outbox 派发与失败上限。

use std::path::PathBuf;

use sqlx::SqlitePool;
use uuid::Uuid;

use domain::repository::{
    BackgroundJobRepository, IdempotencyRepository, NewBackgroundJob, OutboxRepository,
};
use domain::status::{BackgroundJobStatus, IdempotencyStatus, OutboxEventStatus};
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{
    SqliteBackgroundJobRepository, SqliteIdempotencyRepository, SqliteOutboxRepository,
};
use shared::error::ErrorCode;
use shared::time::current_timestamp_iso;

fn temp_db() -> PathBuf {
    let mut base = std::env::temp_dir();
    base.push(format!("creator-os-w3-08-{}.db", Uuid::new_v4()));
    base
}

struct Harness {
    pool: SqlitePool,
    jobs: SqliteBackgroundJobRepository,
    idem: SqliteIdempotencyRepository,
    outbox: SqliteOutboxRepository,
}

async fn setup() -> Harness {
    let pool = connect(temp_db())
        .await
        .expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations");
    Harness {
        jobs: SqliteBackgroundJobRepository::new(pool.clone()),
        idem: SqliteIdempotencyRepository::new(pool.clone()),
        outbox: SqliteOutboxRepository::new(pool.clone()),
        pool,
    }
}

fn new_job(max_attempts: i32) -> NewBackgroundJob {
    NewBackgroundJob {
        id: Uuid::new_v4().to_string(),
        job_code: "test.echo".to_owned(),
        queue_name: "default".to_owned(),
        idempotency_key: None,
        max_attempts,
        input_json: Some(r#"{"hello":"world"}"#.to_owned()),
    }
}

#[tokio::test]
async fn claim_atomically_locks_job_and_increments_attempt() {
    let h = setup().await;
    let created = h.jobs.create(new_job(3)).await.expect("create job");
    assert_eq!(created.status, BackgroundJobStatus::Pending);

    let now = current_timestamp_iso();
    let claimed = h
        .jobs
        .claim_next(None, "worker-a", &now)
        .await
        .expect("claim")
        .expect("one job");
    assert_eq!(claimed.id, created.id);
    assert_eq!(claimed.status, BackgroundJobStatus::Running);
    assert_eq!(claimed.locked_by.as_deref(), Some("worker-a"));
    assert_eq!(claimed.attempt_count, 1);

    // 第二个 Worker 领不到同一任务。
    let second = h
        .jobs
        .claim_next(None, "worker-b", &now)
        .await
        .expect("claim");
    assert!(second.is_none());
}

#[tokio::test]
async fn heartbeat_only_accepted_by_lock_owner() {
    let h = setup().await;
    let created = h.jobs.create(new_job(3)).await.expect("create job");
    let now = current_timestamp_iso();
    let _ = h.jobs.claim_next(None, "owner", &now).await.expect("claim");

    let heartbeat_ok = h.jobs.heartbeat(&created.id, "owner", &now).await;
    assert!(heartbeat_ok.is_ok());

    let heartbeat_stolen = h.jobs.heartbeat(&created.id, "intruder", &now).await;
    assert!(heartbeat_stolen.is_err());
    assert_eq!(
        heartbeat_stolen.expect_err("err").code,
        ErrorCode::NOT_FOUND.code
    );
}

#[tokio::test]
async fn failure_retries_until_max_attempts_then_terminal_failed() {
    let h = setup().await;
    let created = h.jobs.create(new_job(2)).await.expect("create job");
    let now = current_timestamp_iso();

    let _ = h
        .jobs
        .claim_next(None, "worker", &now)
        .await
        .expect("claim");
    h.jobs
        .mark_failed(&created.id, "DB_BUSY", "busy", true, Some(1_000), &now)
        .await
        .expect("first failure");

    let first = h
        .jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(first.status, BackgroundJobStatus::RetryScheduled);
    assert!(first.next_retry_at.is_some());

    // 到期后第二次领取（清退避等待，模拟 next_retry_at 已过期）。
    sqlx::query("UPDATE background_jobs SET next_retry_at = NULL WHERE id = ?")
        .bind(&created.id)
        .execute(&h.pool)
        .await
        .expect("clear backoff");
    let _ = h
        .jobs
        .claim_next(None, "worker", &now)
        .await
        .expect("claim retry");
    h.jobs
        .mark_failed(&created.id, "DB_CORRUPT", "corrupt", false, None, &now)
        .await
        .expect("second failure");
    let terminal = h
        .jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(terminal.status, BackgroundJobStatus::Failed);
    assert!(terminal.next_retry_at.is_none());
}

#[tokio::test]
async fn non_retryable_failure_is_terminal_before_max_attempts() {
    let h = setup().await;
    // 剩余次数充足（max=3，首次失败 attempt=1），但不可重试错误必须直接终态。
    let created = h.jobs.create(new_job(3)).await.expect("create job");
    let now = current_timestamp_iso();
    let _ = h
        .jobs
        .claim_next(None, "worker", &now)
        .await
        .expect("claim");
    h.jobs
        .mark_failed(
            &created.id,
            "VALIDATION_FAILED",
            "参数不合法",
            false,
            None,
            &now,
        )
        .await
        .expect("terminal failure");

    let row = h
        .jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(row.status, BackgroundJobStatus::Failed);
    assert!(row.next_retry_at.is_none());
    assert!(row.locked_by.is_none());
    assert!(row.locked_at.is_none());
    assert!(row.heartbeat_at.is_none());
    assert!(row.completed_at.is_some());

    // 终态任务不再被领取。
    let claimed = h
        .jobs
        .claim_next(None, "other-worker", &now)
        .await
        .expect("claim");
    assert!(claimed.is_none());
}

#[tokio::test]
async fn outbox_non_retryable_failure_is_terminal_before_max_attempts() {
    let h = setup().await;
    let now = current_timestamp_iso();
    let event = h
        .outbox
        .create(domain::repository::NewOutboxEvent {
            id: Uuid::new_v4().to_string(),
            aggregate_type: "project".to_owned(),
            aggregate_id: "p-x".to_owned(),
            event_type: "project.unknown".to_owned(),
            event_version: 1,
            payload_json: "{}".to_owned(),
        })
        .await
        .expect("create event");

    // 不可重试（未注册处理器），即使 max=3、首次失败也直接落 failed。
    h.outbox
        .mark_failed(&event.id, "未注册的事件处理器", false, &now, 3)
        .await
        .expect("terminal failure");

    let row = sqlx::query_as::<_, (String, i32)>(
        "SELECT event_status, attempt_count FROM outbox_events WHERE id = ?",
    )
    .bind(&event.id)
    .fetch_one(&h.pool)
    .await
    .expect("query");
    assert_eq!(row.0, OutboxEventStatus::Failed.as_str());
    assert_eq!(row.1, 1);
    assert!(h.outbox.claim_pending(10).await.expect("claim").is_empty());
}

#[tokio::test]
async fn expired_running_job_is_recovered_and_reclaimable() {
    let h = setup().await;
    let created = h.jobs.create(new_job(3)).await.expect("create job");
    let now = current_timestamp_iso();
    let _ = h
        .jobs
        .claim_next(None, "crashed", &now)
        .await
        .expect("claim");

    // 伪造崩溃：心跳停留在很久以前。
    sqlx::query("UPDATE background_jobs SET heartbeat_at = ? WHERE id = ?")
        .bind("2000-01-01T00:00:00.000Z")
        .bind(&created.id)
        .execute(&h.pool)
        .await
        .expect("stale heartbeat");

    let recovered = h
        .jobs
        .recover_expired("recover", 30_000, &now)
        .await
        .expect("recover");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].id, created.id);
    assert_eq!(recovered[0].status, BackgroundJobStatus::Pending);
    assert!(recovered[0].locked_by.is_none());

    // 回收后可被重新领取。
    let reclaimed = h
        .jobs
        .claim_next(None, "new-worker", &now)
        .await
        .expect("reclaim")
        .expect("reclaimed");
    assert_eq!(reclaimed.id, created.id);
    assert_eq!(reclaimed.locked_by.as_deref(), Some("new-worker"));
}

#[tokio::test]
async fn cancel_request_blocks_claim_and_terminal_cancel() {
    let h = setup().await;
    let created = h.jobs.create(new_job(3)).await.expect("create job");
    let now = current_timestamp_iso();

    h.jobs
        .request_cancel(&created.id, &now)
        .await
        .expect("cancel request");
    let claimed = h
        .jobs
        .claim_next(None, "worker", &now)
        .await
        .expect("claim");
    assert!(claimed.is_none());

    h.jobs
        .mark_cancelled(&created.id, &now)
        .await
        .expect("cancel terminal");
    let row = h
        .jobs
        .find_by_id(&created.id)
        .await
        .expect("find")
        .expect("row");
    assert_eq!(row.status, BackgroundJobStatus::Cancelled);
}

#[tokio::test]
async fn idempotency_replays_same_hash_and_conflicts_on_different_hash() {
    let h = setup().await;
    let outcome = h
        .idem
        .register("background_job", "key-1", "hash-a", None)
        .await
        .expect("register fresh");
    let fresh = match outcome {
        domain::repository::IdempotencyOutcome::Fresh(rec) => rec,
        other => panic!("expected fresh, got {other:?}"),
    };
    assert_eq!(fresh.operation_status, IdempotencyStatus::InProgress);

    let replay = h
        .idem
        .register("background_job", "key-1", "hash-a", None)
        .await
        .expect("replay");
    assert!(matches!(
        replay,
        domain::repository::IdempotencyOutcome::Replayed(_)
    ));

    let conflict = h
        .idem
        .register("background_job", "key-1", "hash-b", None)
        .await
        .expect("conflict");
    assert!(matches!(
        conflict,
        domain::repository::IdempotencyOutcome::Conflict
    ));

    h.idem
        .complete(&fresh.id, Some("job-1"), IdempotencyStatus::Completed)
        .await
        .expect("complete");
    let completed = h
        .idem
        .find("background_job", "key-1")
        .await
        .expect("find")
        .expect("row");
    assert_eq!(completed.operation_status, IdempotencyStatus::Completed);
    assert_eq!(completed.response_reference.as_deref(), Some("job-1"));
}

#[tokio::test]
async fn outbox_publishes_success_and_fails_after_max_attempts() {
    let h = setup().await;
    let now = current_timestamp_iso();

    let event = h
        .outbox
        .create(domain::repository::NewOutboxEvent {
            id: Uuid::new_v4().to_string(),
            aggregate_type: "project".to_owned(),
            aggregate_id: "p-1".to_owned(),
            event_type: "project.created".to_owned(),
            event_version: 1,
            payload_json: r#"{"project_id":"p-1"}"#.to_owned(),
        })
        .await
        .expect("create event");

    let pending = h.outbox.claim_pending(10).await.expect("claim");
    assert_eq!(pending.len(), 1);
    h.outbox
        .mark_published(&event.id, &now)
        .await
        .expect("publish");
    let row = h.outbox.claim_pending(10).await.expect("reclaim");
    assert!(row.is_empty());

    // 失败事件：两次失败后达上限落 failed。
    let failing = h
        .outbox
        .create(domain::repository::NewOutboxEvent {
            id: Uuid::new_v4().to_string(),
            aggregate_type: "project".to_owned(),
            aggregate_id: "p-2".to_owned(),
            event_type: "project.deleted".to_owned(),
            event_version: 1,
            payload_json: "{}".to_owned(),
        })
        .await
        .expect("create failing event");
    h.outbox
        .mark_failed(&failing.id, "boom", true, &now, 2)
        .await
        .expect("first failure");
    let still_pending = h.outbox.claim_pending(10).await.expect("claim").len();
    assert_eq!(still_pending, 1);
    h.outbox
        .mark_failed(&failing.id, "boom", true, &now, 2)
        .await
        .expect("second failure");

    let row = sqlx::query_as::<_, (String,)>("SELECT event_status FROM outbox_events WHERE id = ?")
        .bind(&failing.id)
        .fetch_one(&h.pool)
        .await
        .expect("query");
    assert_eq!(row.0, OutboxEventStatus::Failed.as_str());
}

#[tokio::test]
async fn manual_retry_requeues_failed_job_only() {
    let h = setup().await;
    let now = current_timestamp_iso();

    // 任务 A：失败落终态后可手动重试回到 pending。
    let created = h.jobs.create(new_job(1)).await.expect("create job");
    let _ = h
        .jobs
        .claim_next(None, "worker", &now)
        .await
        .expect("claim");
    h.jobs
        .mark_failed(&created.id, "DB_CORRUPT", "corrupt", false, None, &now)
        .await
        .expect("terminal failure");

    // 任务 B：成功落终态，不可重试。先领取并成功 B，避免与 A 竞争领取顺序。
    let another = h.jobs.create(new_job(1)).await.expect("create");
    let _ = h
        .jobs
        .claim_next(None, "worker", &now)
        .await
        .expect("claim");
    h.jobs
        .mark_succeeded(&another.id, None, 100, &now)
        .await
        .expect("succeed");

    let retried = h.jobs.retry(&created.id, &now).await.expect("retry");
    assert_eq!(retried.status, BackgroundJobStatus::Pending);
    assert_eq!(retried.attempt_count, 0);

    let retry_success = h.jobs.retry(&another.id, &now).await;
    assert!(retry_success.is_err());
    assert_eq!(
        retry_success.expect_err("err").code,
        ErrorCode::JOB_NOT_RETRYABLE.code
    );
}
