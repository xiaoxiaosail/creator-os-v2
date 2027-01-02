//! W3-03 AI 产出物审核与写回集成测试（临时 SQLite 库）。
//!
//! 覆盖任务卡 §6：接受 / 部分接受 / 拒绝全链路；拒绝 / 部分接受必填原因；
//! 版本冲突显式拒绝、不静默覆盖；接受后经 W2 文案服务生成不可变新版本。

use std::path::{Path, PathBuf};

use application::{
    AiReviewService, AiTaskService, ClaimTaskInput, CreateAiTaskInput, ReviewDecisionInput,
    ScriptService, ScriptWritebackAdapter, SubmitArtifactInput, SubmitResultInput,
};
use domain::ai_task::ContextResourceInput;
use domain::status::{AiTaskStatus, ArtifactReviewStatus, TaskApprovalStatus};
use infra_ai::ContextBuilder;
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::project::SqliteProjectRepository;
use infra_sqlite::repository::{SqliteAiTaskRepository, SqliteOutboxRepository};
use infra_sqlite::script::SqliteScriptRepository;
use shared::error::ErrorCode;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w3-03-{}.db", Uuid::new_v4()));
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
        file.set_extension(format!("db{suffix}"));
        let _ = std::fs::remove_file(file);
    }
}

async fn seed_client(pool: &SqlitePool, id: &str) {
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
    .expect("seed ai client");
}

/// 种子平台 / 账号 / 项目，返回项目 ID。
async fn seed_project(pool: &SqlitePool) -> String {
    sqlx::query(
        "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
         VALUES ('plat-1', 'douyin', '抖音', 'video', 'active')",
    )
    .execute(pool)
    .await
    .expect("seed platform");
    sqlx::query(
        "INSERT INTO creator_accounts (id, name, platform_id, status) VALUES ('acc-1', '我的账号', 'plat-1', 'active')",
    )
    .execute(pool)
    .await
    .expect("seed account");
    sqlx::query(
        r#"
        INSERT INTO content_projects
            (id, project_code, project_name, creator_account_id, platform_id,
             project_status, current_stage, revision, created_at, updated_at)
        VALUES ('p1', 'code-p1', '测试项目', 'acc-1', 'plat-1',
                'scripting', 'script', 1, '2027-01-01T00:00:00Z', '2027-01-01T00:00:00Z')
        "#,
    )
    .execute(pool)
    .await
    .expect("seed project");
    "p1".to_owned()
}

/// 种子一条文案聚合根，返回文案 ID。
async fn seed_script(pool: &SqlitePool, project_id: &str, revision: i64) -> String {
    sqlx::query(
        r#"
        INSERT INTO scripts
            (id, project_id, title, current_version_id, script_status, revision, created_at, updated_at)
        VALUES ('s1', ?, '原始文案', NULL, 'draft', ?, '2027-01-01T00:00:00Z', '2027-01-01T00:00:00Z')
        "#,
    )
    .bind(project_id)
    .bind(revision)
    .execute(pool)
    .await
    .expect("seed script");
    "s1".to_owned()
}

fn build_task_service(
    pool: SqlitePool,
) -> AiTaskService<SqliteAiTaskRepository, SqliteOutboxRepository, ContextBuilder> {
    AiTaskService::new(
        SqliteAiTaskRepository::new(pool.clone()),
        SqliteOutboxRepository::new(pool),
        ContextBuilder::new(),
    )
}

type ReviewService = AiReviewService<
    SqliteAiTaskRepository,
    SqliteOutboxRepository,
    SqliteAuditRepository,
    ScriptWritebackAdapter<SqliteScriptRepository, SqliteProjectRepository, SqliteAuditRepository>,
>;

fn build_review_service(pool: SqlitePool) -> ReviewService {
    let script_service = ScriptService::new(
        SqliteScriptRepository::new(pool.clone()),
        SqliteProjectRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    );
    let writeback = ScriptWritebackAdapter::new(script_service);
    AiReviewService::new(
        SqliteAiTaskRepository::new(pool.clone()),
        SqliteOutboxRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool),
        writeback,
    )
}

fn base_input() -> CreateAiTaskInput {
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
        resources: Vec::<ContextResourceInput>::new(),
        created_by: Some("ui".to_owned()),
    }
}

/// 驱动任务走到 `pending_review`，返回任务 ID。
async fn pending_review_task(
    pool: &SqlitePool,
    target_type: Option<&str>,
    target_id: Option<&str>,
    artifact_version: Option<&str>,
    artifact_reference: &str,
) -> String {
    let service = build_task_service(pool.clone());
    let trace = TraceId::generate();

    let draft = service
        .create_task(base_input(), &trace)
        .await
        .expect("create draft");
    service
        .submit_task(&draft.id, &trace)
        .await
        .expect("submit");
    let claim = service
        .claim(
            &draft.id,
            ClaimTaskInput {
                client_id: "client-a".to_owned(),
                idempotency_key: None,
            },
            &trace,
        )
        .await
        .expect("claim");
    service
        .submit_result(
            SubmitResultInput {
                task_id: draft.id.clone(),
                run_id: claim.run.id,
                client_id: "client-a".to_owned(),
                result_status: "succeeded".to_owned(),
                artifact: Some(SubmitArtifactInput {
                    artifact_type: "copy_draft".to_owned(),
                    artifact_reference: artifact_reference.to_owned(),
                    artifact_version: artifact_version.map(str::to_owned),
                    target_object_type: target_type.map(str::to_owned),
                    target_object_id: target_id.map(str::to_owned),
                }),
                question: None,
                error_message: None,
                idempotency_key: None,
            },
            &trace,
        )
        .await
        .expect("submit result");

    draft.id
}

async fn script_version_count(pool: &SqlitePool, script_id: &str) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM script_versions WHERE script_id = ?")
        .bind(script_id)
        .fetch_one(pool)
        .await
        .expect("count script versions")
}

fn doc_body() -> &'static str {
    r#"{"schema_version":1,"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"AI 生成正文"}]}]}"#
}

fn writeback_reference() -> String {
    serde_json::json!({
        "title": "AI 文案",
        "opening": "",
        "body": doc_body(),
        "ending": "",
        "call_to_action": "",
        "publish_caption": "",
        "hashtags": ["#AI"]
    })
    .to_string()
}

#[tokio::test]
async fn reject_requires_reason_and_blocks_writeback() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_client(&pool, "client-a").await;
    let project_id = seed_project(&pool).await;
    let script_id = seed_script(&pool, &project_id, 1).await;

    let review = build_review_service(pool.clone());
    let trace = TraceId::generate();
    let task_id = pending_review_task(
        &pool,
        Some("script"),
        Some(&script_id),
        Some("1"),
        "draft://reject",
    )
    .await;

    // 拒绝未填原因：校验失败。
    let missing = review
        .decide(
            ReviewDecisionInput {
                task_id: task_id.clone(),
                run_id: None,
                artifact_id: None,
                action: "rejected".to_owned(),
                reviewer_id: Some("user-1".to_owned()),
                comment: None,
                accepted_items: Vec::new(),
            },
            &trace,
        )
        .await
        .expect_err("reject without reason must fail");
    assert_eq!(missing.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    // 拒绝填原因：任务 / 产出物 / 结论落库为 rejected。
    let outcome = review
        .decide(
            ReviewDecisionInput {
                task_id: task_id.clone(),
                run_id: None,
                artifact_id: None,
                action: "rejected".to_owned(),
                reviewer_id: Some("user-1".to_owned()),
                comment: Some("不采纳该稿".to_owned()),
                accepted_items: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("reject with reason");
    assert_eq!(outcome.task.status, AiTaskStatus::Rejected);
    assert_eq!(
        outcome.approval.approval_status,
        TaskApprovalStatus::Rejected
    );
    assert_eq!(
        outcome.artifact.review_status,
        ArtifactReviewStatus::Rejected
    );
    assert_eq!(
        outcome.approval.review_comment.as_deref(),
        Some("不采纳该稿")
    );

    // 已拒绝任务不可写回，且不产生新版本。
    let blocked = review
        .writeback(&task_id, &trace)
        .await
        .expect_err("rejected task must not write back");
    assert_eq!(
        blocked.code.as_str(),
        ErrorCode::WORKFLOW_STATE_INVALID.code
    );
    assert_eq!(script_version_count(&pool, &script_id).await, 0);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn partial_accepted_records_scope_and_marks_task_accepted() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_client(&pool, "client-a").await;
    let project_id = seed_project(&pool).await;
    let script_id = seed_script(&pool, &project_id, 1).await;

    let review = build_review_service(pool.clone());
    let trace = TraceId::generate();
    let task_id = pending_review_task(
        &pool,
        Some("script"),
        Some(&script_id),
        Some("1"),
        "draft://partial",
    )
    .await;

    let outcome = review
        .decide(
            ReviewDecisionInput {
                task_id,
                run_id: None,
                artifact_id: None,
                action: "partial_accepted".to_owned(),
                reviewer_id: Some("user-1".to_owned()),
                comment: Some("保留首段".to_owned()),
                accepted_items: vec!["item-1".to_owned()],
            },
            &trace,
        )
        .await
        .expect("partial accepted");

    assert_eq!(outcome.task.status, AiTaskStatus::Accepted);
    assert_eq!(
        outcome.approval.approval_status,
        TaskApprovalStatus::PartialAccepted
    );
    assert_eq!(
        outcome.artifact.review_status,
        ArtifactReviewStatus::PartialAccepted
    );

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn accepted_writeback_creates_immutable_script_version() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_client(&pool, "client-a").await;
    let project_id = seed_project(&pool).await;
    let script_id = seed_script(&pool, &project_id, 1).await;

    let review = build_review_service(pool.clone());
    let trace = TraceId::generate();
    let task_id = pending_review_task(
        &pool,
        Some("script"),
        Some(&script_id),
        Some("1"),
        &writeback_reference(),
    )
    .await;

    let decided = review
        .decide(
            ReviewDecisionInput {
                task_id: task_id.clone(),
                run_id: None,
                artifact_id: None,
                action: "accepted".to_owned(),
                reviewer_id: Some("user-1".to_owned()),
                comment: None,
                accepted_items: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("accepted");
    assert_eq!(decided.task.status, AiTaskStatus::Accepted);

    let outcome = review
        .writeback(&task_id, &trace)
        .await
        .expect("writeback creates version");
    assert_eq!(outcome.target_object_type, "script");
    assert_eq!(outcome.target_object_id, script_id);
    assert_eq!(outcome.new_version_number, 1);
    assert!(!outcome.new_version_id.is_empty());
    assert_eq!(script_version_count(&pool, &script_id).await, 1);

    let source: String =
        sqlx::query_scalar("SELECT version_source FROM script_versions WHERE script_id = ?")
            .bind(&script_id)
            .fetch_one(&pool)
            .await
            .expect("version source");
    assert_eq!(source, "ai");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn conflicting_baseline_revision_is_rejected_without_version() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_client(&pool, "client-a").await;
    let project_id = seed_project(&pool).await;
    // 外部已把文案改到 revision=2；任务基准版本仍为 1。
    let script_id = seed_script(&pool, &project_id, 2).await;

    let review = build_review_service(pool.clone());
    let trace = TraceId::generate();
    let task_id = pending_review_task(
        &pool,
        Some("script"),
        Some(&script_id),
        Some("1"),
        &writeback_reference(),
    )
    .await;

    review
        .decide(
            ReviewDecisionInput {
                task_id: task_id.clone(),
                run_id: None,
                artifact_id: None,
                action: "accepted".to_owned(),
                reviewer_id: Some("user-1".to_owned()),
                comment: None,
                accepted_items: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("accepted");

    let conflict = review
        .writeback(&task_id, &trace)
        .await
        .expect_err("stale baseline must conflict");
    assert_eq!(conflict.code.as_str(), ErrorCode::VERSION_CONFLICT.code);
    assert_eq!(script_version_count(&pool, &script_id).await, 0);

    drop(pool);
    cleanup(&path);
}
