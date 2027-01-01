//! W3-02 AI 任务生命周期与上下文裁剪集成测试（临时 SQLite 库）。
//!
//! 覆盖任务卡 §6：创建 → 提交 → 领取 → 回传待审核全链路；非法状态迁移拒绝；
//! 上下文清单按对象权限裁剪；MCP 客户端可见性语义（pending_submit / 其他客户端不可见）。

use std::path::{Path, PathBuf};

use application::{
    AiTaskService, ClaimTaskInput, CreateAiTaskInput, SubmitArtifactInput, SubmitResultInput,
};
use domain::ai_task::ContextResourceInput;
use domain::status::{AiTaskRunStatus, AiTaskStatus};
use infra_ai::ContextBuilder;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{SqliteAiTaskRepository, SqliteOutboxRepository};
use serde_json::Value;
use shared::error::ErrorCode;
use shared::pagination::PageRequest;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w3-02-{}.db", Uuid::new_v4()));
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

fn cleanup(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.to_path_buf();
        file.set_extension(format!("db{}", suffix));
        let _ = std::fs::remove_file(file);
    }
}

fn build_service(
    pool: SqlitePool,
) -> AiTaskService<SqliteAiTaskRepository, SqliteOutboxRepository, ContextBuilder> {
    AiTaskService::new(
        SqliteAiTaskRepository::new(pool.clone()),
        SqliteOutboxRepository::new(pool),
        ContextBuilder::new(),
    )
}

/// 种子一个已注册 MCP 客户端（满足 `ai_tasks.client_id` 外键约束）。
async fn insert_client(pool: &SqlitePool, id: &str) {
    sqlx::query(
        r#"
        INSERT INTO ai_clients (id, client_code, client_name, client_type, connection_type)
        VALUES (?, ?, ?, ?, ?)
        "#,
    )
    .bind(id)
    .bind(id)
    .bind(format!("测试客户端 {id}"))
    .bind("doubao")
    .bind("mcp_stdio")
    .execute(pool)
    .await
    .expect("insert ai client");
}

fn base_input(resources: Vec<ContextResourceInput>) -> CreateAiTaskInput {
    CreateAiTaskInput {
        task_name: "选题分析".to_owned(),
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
        resources,
        created_by: Some("ui".to_owned()),
    }
}

#[tokio::test]
async fn create_submit_claim_submit_result_ends_in_pending_review() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    insert_client(&pool, "client-a").await;
    let service = build_service(pool.clone());
    let trace = TraceId::generate();

    let resources = vec![
        ContextResourceInput {
            uri: "content_project:p1".to_owned(),
            object_type: "content_project".to_owned(),
            object_id: "p1".to_owned(),
            title: Some("自建项目".to_owned()),
            included: true,
        },
        // 非白名单类型（凭据）：必须被裁剪，不进入上下文清单。
        ContextResourceInput {
            uri: "credential:sec".to_owned(),
            object_type: "credential".to_owned(),
            object_id: "sec".to_owned(),
            title: None,
            included: true,
        },
        // 引用不完整：必须被裁剪。
        ContextResourceInput {
            uri: "asset:".to_owned(),
            object_type: "asset".to_owned(),
            object_id: String::new(),
            title: None,
            included: true,
        },
    ];

    let draft = service
        .create_task(base_input(resources), &trace)
        .await
        .expect("create draft task");
    assert_eq!(draft.status, AiTaskStatus::PendingSubmit);

    // 上下文快照：仅白名单完整引用纳入；被裁剪条目保留为排除记录。
    let snapshot: Value = serde_json::from_str(draft.input_reference.as_deref().expect("snapshot"))
        .expect("parse snapshot json");
    let resources = snapshot["resources"].as_array().expect("resources array");
    let included: Vec<_> = resources
        .iter()
        .filter(|r| r["included"].as_bool() == Some(true))
        .collect();
    let excluded: Vec<_> = resources
        .iter()
        .filter(|r| r["included"].as_bool() == Some(false))
        .collect();
    assert_eq!(included.len(), 1);
    assert_eq!(excluded.len(), 2);
    assert_eq!(included[0]["object_type"], "content_project");

    // 未提交任务对 MCP 客户端不可见。
    let claimable = service.get_claimable(&draft.id, "client-a", &trace).await;
    assert!(claimable.is_err());
    assert_eq!(
        claimable.unwrap_err().code.as_str(),
        ErrorCode::NOT_FOUND.code
    );

    let submitted = service
        .submit_task(&draft.id, &trace)
        .await
        .expect("submit");
    assert_eq!(submitted.status, AiTaskStatus::Submitted);

    let page = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    }
    .validated(&trace)
    .expect("validated page");
    let visible = service
        .list_visible("client-a", &Default::default(), &page)
        .await
        .expect("list visible");
    assert_eq!(visible.total, 1);

    let claim = service
        .claim(
            &submitted.id,
            ClaimTaskInput {
                client_id: "client-a".to_owned(),
                idempotency_key: Some("claim-1".to_owned()),
            },
            &trace,
        )
        .await
        .expect("claim task");
    assert_eq!(claim.task.status, AiTaskStatus::Running);
    assert_eq!(claim.run.execution_status, AiTaskRunStatus::Running);

    let outcome = service
        .submit_result(
            SubmitResultInput {
                task_id: submitted.id.clone(),
                run_id: claim.run.id.clone(),
                client_id: "client-a".to_owned(),
                result_status: "succeeded".to_owned(),
                artifact: Some(SubmitArtifactInput {
                    artifact_type: "copy_draft".to_owned(),
                    artifact_reference: "draft://v1".to_owned(),
                    artifact_version: Some("v1".to_owned()),
                    target_object_type: Some("content_project".to_owned()),
                    target_object_id: Some("p1".to_owned()),
                }),
                question: None,
                error_message: None,
                idempotency_key: None,
            },
            &trace,
        )
        .await
        .expect("submit succeeded result");

    assert_eq!(outcome.task_status, AiTaskStatus::PendingReview);
    assert_eq!(outcome.run_status, AiTaskRunStatus::Succeeded);
    assert!(outcome.review_required);
    let artifact_id = outcome.artifact_id.expect("artifact recorded");

    let artifacts = service
        .list_artifacts(&claim.run.id)
        .await
        .expect("list artifacts");
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].id, artifact_id);
    assert_eq!(
        artifacts[0].review_status,
        domain::status::ArtifactReviewStatus::Pending
    );

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn illegal_transition_and_foreign_client_are_rejected() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    insert_client(&pool, "client-a").await;
    insert_client(&pool, "client-b").await;
    let service = build_service(pool.clone());
    let trace = TraceId::generate();

    let draft = service
        .create_task(base_input(Vec::new()), &trace)
        .await
        .expect("create draft");
    service
        .submit_task(&draft.id, &trace)
        .await
        .expect("submit once");

    // 重复提交：submitted -> pending_submit 为非法迁移。
    let resubmit = service.submit_task(&draft.id, &trace).await;
    let err = resubmit.expect_err("illegal resubmit rejected");
    assert_eq!(err.code.as_str(), ErrorCode::WORKFLOW_STATE_INVALID.code);

    service
        .claim(
            &draft.id,
            ClaimTaskInput {
                client_id: "client-a".to_owned(),
                idempotency_key: None,
            },
            &trace,
        )
        .await
        .expect("client-a claims");

    // 其他客户端不可见已被领取的任务。
    let foreign = service.get_claimable(&draft.id, "client-b", &trace).await;
    let err = foreign.expect_err("foreign client rejected");
    assert_eq!(err.code.as_str(), ErrorCode::PERMISSION_DENIED.code);

    // 终态执行记录不可再次回传：先回传失败路径。
    let task = service
        .get(&draft.id, &trace)
        .await
        .expect("task after claim");
    let run = service
        .latest_run(&task.id)
        .await
        .expect("latest run")
        .expect("run exists");
    let failed = service
        .submit_result(
            SubmitResultInput {
                task_id: task.id.clone(),
                run_id: run.id.clone(),
                client_id: "client-a".to_owned(),
                result_status: "failed".to_owned(),
                artifact: None,
                question: None,
                error_message: Some("上游超时".to_owned()),
                idempotency_key: None,
            },
            &trace,
        )
        .await
        .expect("submit failed");
    assert_eq!(failed.task_status, AiTaskStatus::Failed);

    // 终态任务再次回传被拒绝。
    let replay = service
        .submit_result(
            SubmitResultInput {
                task_id: task.id,
                run_id: run.id,
                client_id: "client-a".to_owned(),
                result_status: "succeeded".to_owned(),
                artifact: None,
                question: None,
                error_message: None,
                idempotency_key: None,
            },
            &trace,
        )
        .await;
    let err = replay.expect_err("terminal replay rejected");
    assert_eq!(err.code.as_str(), ErrorCode::WORKFLOW_STATE_INVALID.code);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn direct_api_task_requires_provider_and_model() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    let service = build_service(pool);
    let trace = TraceId::generate();

    let mut input = base_input(Vec::new());
    input.connection_type = "direct_api".to_owned();
    let err = service
        .create_task(input, &trace)
        .await
        .expect_err("direct api without provider/model rejected");
    assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    cleanup(&path);
}
