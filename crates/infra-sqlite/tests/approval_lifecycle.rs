//! W3-04 执行前审批生命周期集成测试（临时 SQLite 库）。
//!
//! 覆盖任务卡 §5/§6：
//! - 状态机：pending → approved / rejected / cancelled / expired / destroyed；终态不可重开；
//! - 今日 / 历史分组按 `approval_date` 本地日历日划分；
//! - 历史 pending 且从未审核记录在 `approval_date + 8 天 00:00` 销毁，清空载荷；
//!   第 7 天不销毁、已审核 / 已批准记录不销毁；
//! - 执行前校验：未销毁、approved、绑定一致、内容哈希与目标版本一致；
//! - 审计与 Outbox 事件随状态转移落库。

use std::path::{Path, PathBuf};

use application::{
    ApprovalDecision, ApprovalService, ExecutionApprovalRequest, ProposeApprovalInput,
};
use domain::repository::{AiApprovalRepository, ApprovalListQuery, NewAiApproval};
use domain::status::ApprovalStatus;
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{SqliteAiApprovalRepository, SqliteOutboxRepository};
use shared::error::ErrorCode;
use shared::time::current_local_date;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w3-04-{}.db", Uuid::new_v4()));
    path
}

async fn apply_all(path: &Path) -> SqlitePool {
    let pool = connect(path).await.expect("open temporary sqlite database");
    let runner = MigrationRunner::new("0.0.0-test");
    runner
        .run(&pool)
        .await
        .expect("apply migrations on empty database");
    pool
}

async fn insert_client(pool: &SqlitePool) -> String {
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"
        INSERT INTO ai_clients (id, client_code, client_name, client_type, connection_type)
        VALUES (?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind("client-001")
    .bind("测试客户端")
    .bind("doubao")
    .bind("mcp_stdio")
    .execute(pool)
    .await
    .expect("insert ai client");
    id
}

async fn seed_task(pool: &SqlitePool, task_id: &str) {
    let client_id = insert_client(pool).await;
    sqlx::query(
        r#"
        INSERT INTO ai_tasks (id, task_name, task_type, connection_type, client_id, source_module, task_status)
        VALUES (?, ?, ?, ?, ?, ?, 'pending_submit')
        "#,
    )
    .bind(task_id)
    .bind("审批任务")
    .bind("content_review")
    .bind("external_mcp")
    .bind(&client_id)
    .bind("content_project")
    .execute(pool)
    .await
    .expect("seed ai task");
    sqlx::query(
        r#"
        INSERT INTO ai_task_runs (id, ai_task_id, run_number, execution_status)
        VALUES (?, ?, 1, 'pending')
        "#,
    )
    .bind("run-1")
    .bind(task_id)
    .execute(pool)
    .await
    .expect("seed ai task run");
}

fn build_service(
    pool: &SqlitePool,
) -> ApprovalService<SqliteAiApprovalRepository, SqliteOutboxRepository, SqliteAuditRepository> {
    ApprovalService::new(
        SqliteAiApprovalRepository::new(pool.clone()),
        SqliteOutboxRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    )
}

fn reference(version: &str, hash: &str) -> String {
    format!("artifact://art-1?version={version}&hash={hash}")
}

fn seeded_approval(
    task_id: &str,
    approval_date: &str,
    status: ApprovalStatus,
    reference: Option<&str>,
) -> NewAiApproval {
    NewAiApproval {
        id: Uuid::new_v4().to_string(),
        task_id: task_id.to_owned(),
        task_run_id: Some("run-1".to_owned()),
        operation_type: "script_overwrite".to_owned(),
        target_object_type: "script_version".to_owned(),
        target_object_id: Some("sv-1".to_owned()),
        proposed_change_reference: reference.map(|r| r.to_owned()),
        status,
        approver_id: None,
        approval_comment: None,
        approval_date: approval_date.to_owned(),
    }
}

/// 直接把已审核 / 已批准的时间戳写入库（测试夹具；生产路径由服务层条件转移写入）。
async fn mark_reviewed(pool: &SqlitePool, id: &str, approved: bool) {
    if approved {
        sqlx::query("UPDATE ai_approvals SET reviewed_at = ?, approved_at = ? WHERE id = ?")
            .bind("2026-12-01T00:00:00Z")
            .bind("2026-12-01T00:00:00Z")
            .bind(id)
            .execute(pool)
            .await
            .expect("stamp reviewed + approved");
    } else {
        sqlx::query("UPDATE ai_approvals SET reviewed_at = ? WHERE id = ?")
            .bind("2026-12-01T00:00:00Z")
            .bind(id)
            .execute(pool)
            .await
            .expect("stamp reviewed");
    }
}

#[tokio::test]
async fn propose_then_approve_writes_audit_and_outbox() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_task(&pool, "task-1").await;
    let service = build_service(&pool);
    let trace = TraceId::generate();

    let created = service
        .propose(
            ProposeApprovalInput {
                task_id: "task-1".to_owned(),
                task_run_id: Some("run-1".to_owned()),
                operation_type: "script_overwrite".to_owned(),
                target_object_type: "script_version".to_owned(),
                target_object_id: Some("sv-1".to_owned()),
                proposed_change_reference: reference("2", "aaa"),
            },
            &trace,
        )
        .await
        .expect("propose approval");
    assert_eq!(created.status, ApprovalStatus::Pending);
    assert_eq!(created.approval_date, current_local_date());

    let approved = service
        .decide(
            &created.id,
            ApprovalDecision::Approve {
                approver_id: Some("user-1".to_owned()),
                comment: Some("同意覆盖".to_owned()),
            },
            &trace,
        )
        .await
        .expect("approve approval");
    assert_eq!(approved.status, ApprovalStatus::Approved);
    assert!(approved.approved_at.is_some());
    assert!(approved.reviewed_at.is_some());

    let audit_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_id = ? AND action_type IN ('approval.created', 'approval.approved')",
    )
    .bind(&created.id)
    .fetch_one(&pool)
    .await
    .expect("count audit rows");
    assert_eq!(audit_count, 2);

    let event_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM outbox_events WHERE aggregate_id = ?")
            .bind(&created.id)
            .fetch_one(&pool)
            .await
            .expect("count outbox events");
    assert_eq!(event_count, 2);

    drop(pool);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn reject_requires_comment_and_terminal_cannot_reopen() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_task(&pool, "task-1").await;
    let service = build_service(&pool);
    let trace = TraceId::generate();

    let created = service
        .propose(
            ProposeApprovalInput {
                task_id: "task-1".to_owned(),
                task_run_id: None,
                operation_type: "publish_execute".to_owned(),
                target_object_type: "content_project".to_owned(),
                target_object_id: Some("proj-1".to_owned()),
                proposed_change_reference: reference("1", "bbb"),
            },
            &trace,
        )
        .await
        .expect("propose approval");

    let empty_comment = service
        .decide(
            &created.id,
            ApprovalDecision::Reject {
                comment: String::new(),
            },
            &trace,
        )
        .await;
    assert_eq!(
        empty_comment.expect_err("comment required").code,
        ErrorCode::VALIDATION_FAILED.code
    );

    let rejected = service
        .decide(
            &created.id,
            ApprovalDecision::RequestChange {
                comment: "大纲需要重写".to_owned(),
            },
            &trace,
        )
        .await
        .expect("request change");
    assert_eq!(rejected.status, ApprovalStatus::Rejected);

    // 终态不可重开：再点通过必须失败。
    let reopen = service
        .decide(
            &rejected.id,
            ApprovalDecision::Approve {
                approver_id: Some("user-1".to_owned()),
                comment: None,
            },
            &trace,
        )
        .await;
    assert_eq!(
        reopen.expect_err("terminal state locked").code,
        ErrorCode::INVALID_STATE.code
    );

    drop(pool);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn today_and_history_grouping_follows_local_calendar_day() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_task(&pool, "task-1").await;
    let repo = SqliteAiApprovalRepository::new(pool.clone());
    let service = build_service(&pool);
    let trace = TraceId::generate();
    let today = current_local_date();
    let yesterday = chrono::Local::now()
        .date_naive()
        .checked_sub_days(chrono::Days::new(3))
        .expect("date subtraction")
        .to_string();

    let _today_record = service
        .propose(
            ProposeApprovalInput {
                task_id: "task-1".to_owned(),
                task_run_id: None,
                operation_type: "script_overwrite".to_owned(),
                target_object_type: "script_version".to_owned(),
                target_object_id: Some("sv-1".to_owned()),
                proposed_change_reference: reference("1", "aaa"),
            },
            &trace,
        )
        .await
        .expect("propose today approval");

    repo.create(seeded_approval(
        "task-1",
        &yesterday,
        ApprovalStatus::Pending,
        Some(&reference("1", "ccc")),
    ))
    .await
    .expect("seed history approval");

    let today_list = service
        .list(
            &ApprovalListQuery {
                scope: "today".to_owned(),
                status: None,
                operation_type: None,
                task_id: None,
                today_date: today.clone(),
                limit: 50,
            },
            &trace,
        )
        .await
        .expect("list today");
    assert_eq!(today_list.len(), 1);
    assert_eq!(today_list[0].approval_date, today);

    let history_list = service
        .list(
            &ApprovalListQuery {
                scope: "history".to_owned(),
                status: None,
                operation_type: None,
                task_id: None,
                today_date: today,
                limit: 50,
            },
            &trace,
        )
        .await
        .expect("list history");
    assert_eq!(history_list.len(), 1);
    assert_eq!(history_list[0].approval_date, yesterday);

    drop(pool);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn destruction_hits_day_eight_but_not_day_seven_and_skips_reviewed() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_task(&pool, "task-1").await;
    let repo = SqliteAiApprovalRepository::new(pool.clone());
    let service = build_service(&pool);
    let trace = TraceId::generate();

    let today = chrono::Local::now().date_naive();
    let day = |n: u64| {
        today
            .checked_sub_days(chrono::Days::new(n))
            .expect("date subtraction")
            .to_string()
    };

    // 第 7 天：未到期，保留。
    let day7 = repo
        .create(seeded_approval(
            "task-1",
            &day(7),
            ApprovalStatus::Pending,
            Some(&reference("1", "aaa")),
        ))
        .await
        .expect("seed day-7 pending");
    // 第 8 天：到期销毁，清空载荷。
    let day8 = repo
        .create(seeded_approval(
            "task-1",
            &day(8),
            ApprovalStatus::Pending,
            Some(&reference("1", "bbb")),
        ))
        .await
        .expect("seed day-8 pending");
    // 第 30 天但已审核（rejected）：不销毁。
    let reviewed = repo
        .create(seeded_approval(
            "task-1",
            &day(30),
            ApprovalStatus::Rejected,
            Some(&reference("1", "ccc")),
        ))
        .await
        .expect("seed reviewed old");
    mark_reviewed(&pool, &reviewed.id, false).await;
    // 第 30 天但已批准：不销毁。
    let approved_old = repo
        .create(seeded_approval(
            "task-1",
            &day(30),
            ApprovalStatus::Approved,
            Some(&reference("1", "ddd")),
        ))
        .await
        .expect("seed approved old");
    mark_reviewed(&pool, &approved_old.id, true).await;

    let today_iso = current_local_date();
    let destroyed = service
        .sweep_due_destructions(&today_iso, &trace)
        .await
        .expect("sweep destructions");
    assert_eq!(destroyed.len(), 1);
    assert_eq!(destroyed[0].id, day8.id);

    let day7_after = repo
        .find_by_id(&day7.id)
        .await
        .expect("query day7")
        .expect("exists");
    assert_eq!(day7_after.status, ApprovalStatus::Pending);
    assert!(day7_after.proposed_change_reference.is_some());
    assert!(day7_after.destroyed_at.is_none());

    let day8_after = repo
        .find_by_id(&day8.id)
        .await
        .expect("query day8")
        .expect("exists");
    assert_eq!(day8_after.status, ApprovalStatus::Destroyed);
    assert!(day8_after.proposed_change_reference.is_none());
    assert!(day8_after.approval_comment.is_none());
    assert!(day8_after.destroyed_at.is_some());

    let reviewed_after = repo
        .find_by_id(&reviewed.id)
        .await
        .expect("query reviewed")
        .expect("exists");
    assert_eq!(reviewed_after.status, ApprovalStatus::Rejected);
    let approved_after = repo
        .find_by_id(&approved_old.id)
        .await
        .expect("query approved old")
        .expect("exists");
    assert_eq!(approved_after.status, ApprovalStatus::Approved);

    let audit_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_id = ? AND action_type = 'approval.destroyed'",
    )
    .bind(&day8.id)
    .fetch_one(&pool)
    .await
    .expect("count destroyed audit");
    assert_eq!(audit_count, 1);

    drop(pool);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn execution_validation_checks_status_binding_hash_and_version() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_task(&pool, "task-1").await;
    let repo = SqliteAiApprovalRepository::new(pool.clone());
    let service = build_service(&pool);
    let trace = TraceId::generate();

    let approved = repo
        .create(seeded_approval(
            "task-1",
            "2027-01-01",
            ApprovalStatus::Approved,
            Some(&reference("2", "aaa")),
        ))
        .await
        .expect("seed approved");
    mark_reviewed(&pool, &approved.id, true).await;

    let base_req = ExecutionApprovalRequest {
        approval_id: approved.id.clone(),
        task_id: "task-1".to_owned(),
        task_run_id: Some("run-1".to_owned()),
        operation_type: "script_overwrite".to_owned(),
        target_object_type: "script_version".to_owned(),
        target_object_id: Some("sv-1".to_owned()),
        proposed_change_reference: Some(reference("2", "aaa")),
        target_version: Some("2".to_owned()),
        actor_source: "ai_mcp".to_owned(),
    };

    let ok = service
        .validate_for_execution(&base_req, &trace)
        .await
        .expect("matching approval passes");
    assert_eq!(ok.id, approved.id);

    // 哈希变化 → 失效。
    let hash_changed = ExecutionApprovalRequest {
        proposed_change_reference: Some(reference("2", "zzz")),
        ..base_req.clone()
    };
    let err = service
        .validate_for_execution(&hash_changed, &trace)
        .await
        .expect_err("hash mismatch rejected");
    assert_eq!(err.code, ErrorCode::APPROVAL_EXPIRED.code);

    // 版本变化 → 失效。
    let version_changed = ExecutionApprovalRequest {
        target_version: Some("3".to_owned()),
        ..base_req.clone()
    };
    let err = service
        .validate_for_execution(&version_changed, &trace)
        .await
        .expect_err("version mismatch rejected");
    assert_eq!(err.code, ErrorCode::APPROVAL_EXPIRED.code);

    // 绑定任务不一致 → 要求重新审批。
    let binding_mismatch = ExecutionApprovalRequest {
        task_id: "task-other".to_owned(),
        ..base_req.clone()
    };
    let err = service
        .validate_for_execution(&binding_mismatch, &trace)
        .await
        .expect_err("binding mismatch rejected");
    assert_eq!(err.code, ErrorCode::APPROVAL_REQUIRED.code);

    // 内容变化后失效：pending/approved → expired。
    let invalidated = service
        .invalidate(&approved.id, &trace)
        .await
        .expect("invalidate approval");
    assert_eq!(invalidated.status, ApprovalStatus::Expired);
    let err = service
        .validate_for_execution(&base_req, &trace)
        .await
        .expect_err("expired approval rejected");
    assert_eq!(err.code, ErrorCode::APPROVAL_EXPIRED.code);

    drop(pool);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn cancelled_approval_cannot_execute_and_pending_requires_approval() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_task(&pool, "task-1").await;
    let repo = SqliteAiApprovalRepository::new(pool.clone());
    let service = build_service(&pool);
    let trace = TraceId::generate();

    let pending = repo
        .create(seeded_approval(
            "task-1",
            "2027-01-01",
            ApprovalStatus::Pending,
            Some(&reference("1", "aaa")),
        ))
        .await
        .expect("seed pending");
    let cancelled = repo
        .create(seeded_approval(
            "task-1",
            "2027-01-01",
            ApprovalStatus::Cancelled,
            Some(&reference("1", "bbb")),
        ))
        .await
        .expect("seed cancelled");

    let req = ExecutionApprovalRequest {
        approval_id: pending.id.clone(),
        task_id: "task-1".to_owned(),
        task_run_id: Some("run-1".to_owned()),
        operation_type: "script_overwrite".to_owned(),
        target_object_type: "script_version".to_owned(),
        target_object_id: Some("sv-1".to_owned()),
        proposed_change_reference: Some(reference("1", "aaa")),
        target_version: Some("1".to_owned()),
        actor_source: "user".to_owned(),
    };
    let err = service
        .validate_for_execution(&req, &trace)
        .await
        .expect_err("pending requires approval");
    assert_eq!(err.code, ErrorCode::APPROVAL_REQUIRED.code);

    let cancelled_req = ExecutionApprovalRequest {
        approval_id: cancelled.id.clone(),
        ..req.clone()
    };
    let err = service
        .validate_for_execution(&cancelled_req, &trace)
        .await
        .expect_err("cancelled rejected");
    assert_eq!(err.code, ErrorCode::APPROVAL_EXPIRED.code);

    // 取消命令：pending 可取消。
    let cancelled_record = service
        .cancel(&pending.id, &trace)
        .await
        .expect("cancel pending");
    assert_eq!(cancelled_record.status, ApprovalStatus::Cancelled);

    drop(pool);
    let _ = std::fs::remove_file(path);
}
