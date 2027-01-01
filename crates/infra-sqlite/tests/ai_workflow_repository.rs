//! W3-01 AI/MCP/Skills/工作流域表与仓储集成测试（临时 SQLite 库）。
//!
//! 覆盖任务卡 §6：迁移落地表清单、仓储读写往返、唯一约束、外键约束、状态枚举落库与解析。

use std::path::{Path, PathBuf};

use domain::repository::{
    AiApprovalRepository, AiTaskRepository, NewAiApproval, NewAiTask, NewWorkflowRun,
    WorkflowRunRepository,
};
use domain::status::{AiTaskStatus, ApprovalStatus, WorkflowRunStatus};
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{
    SqliteAiApprovalRepository, SqliteAiTaskRepository, SqliteWorkflowRunRepository,
};
use sqlx::SqlitePool;
use uuid::Uuid;

/// 本卡（0200–0299）应创建的全部表。
const EXPECTED_TABLES: &[&str] = &[
    "ai_clients",
    "mcp_servers",
    "mcp_tools",
    "skills",
    "ai_tasks",
    "ai_task_runs",
    "ai_task_steps",
    "ai_task_artifacts",
    "ai_task_approvals",
    "ai_tool_calls",
    "ai_usage_records",
    "ai_approvals",
    "workflow_definitions",
    "workflow_runs",
    "workflow_step_runs",
    "ai_credentials_refs",
];

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w3-01-{}.db", Uuid::new_v4()));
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

async fn table_exists(pool: &SqlitePool, name: &str) -> bool {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?")
            .bind(name)
            .fetch_optional(pool)
            .await
            .expect("query sqlite_master");
    row.is_some()
}

fn cleanup(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.to_path_buf();
        file.set_extension(format!("db{}", suffix));
        let _ = std::fs::remove_file(file);
    }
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

#[tokio::test]
async fn w3_tables_are_created() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in EXPECTED_TABLES {
        assert!(table_exists(&pool, table).await, "missing table: {table}");
    }

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn ai_task_repository_roundtrip_and_status_update() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    let client_id = insert_client(&pool).await;

    let repo = SqliteAiTaskRepository::new(pool.clone());
    let new_task = NewAiTask {
        id: Uuid::new_v4().to_string(),
        task_name: "选题研究任务".to_string(),
        task_type: "deep_research".to_string(),
        connection_type: "direct_api".to_string(),
        provider_id: None,
        model_id: None,
        client_id: Some(client_id),
        source_module: "content_project".to_string(),
        source_object_type: Some("project".to_string()),
        source_object_id: Some("proj-001".to_string()),
        related_project_id: Some("proj-001".to_string()),
        status: AiTaskStatus::PendingSubmit,
        priority: 0,
        input_summary: Some("研究发泡陶瓷外墙板选题".to_string()),
        input_reference: None,
        created_by: Some("tester".to_string()),
    };

    let created = repo.create(new_task.clone()).await.expect("create ai task");
    assert_eq!(created.task_name, new_task.task_name);
    assert_eq!(created.status, AiTaskStatus::PendingSubmit);

    let found = repo
        .find_by_id(&created.id)
        .await
        .expect("query ai task")
        .expect("task row exists");
    assert_eq!(found.id, created.id);
    assert_eq!(found.task_type, "deep_research");
    assert_eq!(found.related_project_id.as_deref(), Some("proj-001"));

    // 合法状态转移：pending_submit -> submitted。
    repo.update_status(&created.id, AiTaskStatus::Submitted)
        .await
        .expect("legal status transition");
    let updated = repo
        .find_by_id(&created.id)
        .await
        .expect("query updated task")
        .expect("task row exists");
    assert_eq!(updated.status, AiTaskStatus::Submitted);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn ai_task_runs_unique_and_fk_constraints_hold() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    let client_id = insert_client(&pool).await;

    let task_id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"
        INSERT INTO ai_tasks (id, task_name, task_type, connection_type, client_id, source_module, task_status)
        VALUES (?, ?, ?, ?, ?, ?, 'pending_submit')
        "#,
    )
    .bind(&task_id)
    .bind("约束校验任务")
    .bind("deep_research")
    .bind("direct_api")
    .bind(&client_id)
    .bind("content_project")
    .execute(&pool)
    .await
    .expect("insert ai task");

    // 同一任务第 1 次运行可插入；重复 run_number 被唯一约束拒绝。
    sqlx::query(
        r#"
        INSERT INTO ai_task_runs (id, ai_task_id, run_number, execution_status)
        VALUES (?, ?, 1, 'pending')
        "#,
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&task_id)
    .execute(&pool)
    .await
    .expect("first run number 1 accepted");

    let duplicate = sqlx::query(
        r#"
        INSERT INTO ai_task_runs (id, ai_task_id, run_number, execution_status)
        VALUES (?, ?, 1, 'pending')
        "#,
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&task_id)
    .execute(&pool)
    .await;
    assert!(
        duplicate.is_err(),
        "duplicate (task_id, run_number) must be rejected"
    );

    // MCP 工具外键：未知 server_id 被拒绝。
    sqlx::query(
        r#"
        INSERT INTO mcp_servers (id, server_code, server_name, configuration_json)
        VALUES (?, 'server-001', '研究服务', '{}')
        "#,
    )
    .bind(Uuid::new_v4().to_string())
    .execute(&pool)
    .await
    .expect("insert mcp server");

    let orphan_tool = sqlx::query(
        r#"
        INSERT INTO mcp_tools (id, server_id, tool_name, input_schema_json, version)
        VALUES (?, 'missing-server', 'topic_search', '{}', '1.0.0')
        "#,
    )
    .bind(Uuid::new_v4().to_string())
    .execute(&pool)
    .await;
    assert!(
        orphan_tool.is_err(),
        "tool without valid server FK must be rejected"
    );

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn approval_repository_roundtrip() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    let client_id = insert_client(&pool).await;

    let task_id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"
        INSERT INTO ai_tasks (id, task_name, task_type, connection_type, client_id, source_module, task_status)
        VALUES (?, ?, ?, ?, ?, ?, 'pending_submit')
        "#,
    )
    .bind(&task_id)
    .bind("审批任务")
    .bind("content_review")
    .bind("external_mcp")
    .bind(&client_id)
    .bind("content_project")
    .execute(&pool)
    .await
    .expect("insert ai task");

    let repo = SqliteAiApprovalRepository::new(pool.clone());
    let new_approval = NewAiApproval {
        id: Uuid::new_v4().to_string(),
        task_id: task_id.clone(),
        task_run_id: None,
        operation_type: "publish".to_string(),
        target_object_type: "content".to_string(),
        target_object_id: Some("content-001".to_string()),
        proposed_change_reference: None,
        status: ApprovalStatus::Pending,
        approver_id: None,
        approval_comment: None,
        approval_date: "2027-01-01".to_string(),
    };

    let created = repo.create(new_approval).await.expect("create approval");
    assert_eq!(created.status, ApprovalStatus::Pending);
    assert_eq!(created.operation_type, "publish");

    let found = repo
        .find_by_id(&created.id)
        .await
        .expect("query approval")
        .expect("approval row exists");
    assert_eq!(found.id, created.id);
    assert_eq!(found.target_object_id.as_deref(), Some("content-001"));

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn workflow_run_repository_roundtrip() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let definition_id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"
        INSERT INTO workflow_definitions (id, workflow_code, workflow_name, workflow_version, definition_json, status)
        VALUES (?, 'topic_research', '选题研究流', '1.0.0', '{}', 'draft')
        "#,
    )
    .bind(&definition_id)
    .execute(&pool)
    .await
    .expect("insert workflow definition");

    let repo = SqliteWorkflowRunRepository::new(pool.clone());
    let new_run = NewWorkflowRun {
        id: Uuid::new_v4().to_string(),
        workflow_definition_id: definition_id.clone(),
        related_project_id: Some("proj-001".to_string()),
        status: WorkflowRunStatus::Pending,
        current_step: None,
        execution_context_json: Some(r#"{"channel":"web"}"#.to_string()),
    };

    let created = repo.create(new_run).await.expect("create workflow run");
    assert_eq!(created.status, WorkflowRunStatus::Pending);
    assert_eq!(created.workflow_definition_id, definition_id);

    let found = repo
        .find_by_id(&created.id)
        .await
        .expect("query workflow run")
        .expect("workflow run row exists");
    assert_eq!(found.id, created.id);
    assert_eq!(found.related_project_id.as_deref(), Some("proj-001"));

    drop(pool);
    cleanup(&path);
}
