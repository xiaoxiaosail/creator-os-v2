//! W2-02 内容项目域仓储 SQLite 契约测试（临时库）。
//!
//! 覆盖任务卡 §6：迁移落地项目 / 阶段 / 任务 / 备注 / 标签 / 关联表、项目 CRUD 与乐观锁、
//! 状态 / 阶段推进、任务 / 备注读写、标签 / 关联追加、唯一约束、外键校验、分页与审计落库。

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use domain::project::{
    ContentProject, ProjectAuditPort, ProjectListQuery, ProjectNote, ProjectNoteRepository,
    ProjectRelation, ProjectRelationRepository, ProjectRepository, ProjectStage, ProjectStatus,
    ProjectTag, ProjectTask, ProjectTaskRepository,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::project::{
    SqliteProjectNoteRepository, SqliteProjectRelationRepository, SqliteProjectRepository,
    SqliteProjectTaskRepository,
};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::pagination::PageRequest;
use shared::trace::TraceId;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-02-{}.db", Uuid::new_v4()));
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

async fn table_exists(pool: &SqlitePool, name: &str) -> bool {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?")
            .bind(name)
            .fetch_optional(pool)
            .await
            .expect("query sqlite_master");
    row.is_some()
}

async fn seed_platform_and_account(pool: &SqlitePool) {
    sqlx::query(
        "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
         VALUES (?, ?, ?, 'video', 'active')",
    )
    .bind("plat-1")
    .bind("douyin")
    .bind("抖音")
    .execute(pool)
    .await
    .expect("seed platform");
    sqlx::query(
        "INSERT INTO creator_accounts (id, name, platform_id, status) VALUES (?, ?, ?, 'active')",
    )
    .bind("acc-1")
    .bind("我的账号")
    .bind("plat-1")
    .execute(pool)
    .await
    .expect("seed account");
}

fn sample_project(id: &str, status: ProjectStatus, stage: ProjectStage) -> ContentProject {
    let now = "2027-01-01T00:00:00Z".to_owned();
    ContentProject {
        id: id.to_owned(),
        project_code: format!("code-{id}"),
        project_name: "测试项目".to_owned(),
        creator_account_id: "acc-1".to_owned(),
        platform_id: "plat-1".to_owned(),
        description: None,
        content_type: Some("video".to_owned()),
        primary_goal: None,
        target_audience: None,
        project_status: status,
        current_stage: stage,
        planned_publish_at: None,
        actual_publish_at: None,
        created_by: None,
        revision: 1,
        created_at: now.clone(),
        updated_at: now,
        archived_at: None,
        deleted_at: None,
    }
}

#[tokio::test]
async fn migration_creates_project_tables() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "tags",
        "content_projects",
        "project_tags",
        "project_stages",
        "project_tasks",
        "project_relations",
        "project_notes",
    ] {
        assert!(table_exists(&pool, table).await, "missing table: {table}");
    }

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn project_create_get_update_state_roundtrip() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    let repo = SqliteProjectRepository::new(pool.clone());
    let project = sample_project("proj-1", ProjectStatus::Inspiration, ProjectStage::Overview);
    repo.create(&project).await.expect("create");

    let loaded = repo
        .find_by_id("proj-1")
        .await
        .expect("find")
        .expect("project exists");
    assert_eq!(loaded.project_name, "测试项目");
    assert_eq!(loaded.revision, 1);
    assert_eq!(loaded.project_status, ProjectStatus::Inspiration);
    assert_eq!(loaded.current_stage, ProjectStage::Overview);

    // 编辑：版本号 1 → 2。
    let mut updated = loaded.clone();
    updated.project_name = "改后项目".to_owned();
    updated.revision = 2;
    let affected = repo.update(&updated, 1).await.expect("update");
    assert_eq!(affected, 1);
    let edited = repo.find_by_id("proj-1").await.expect("find").unwrap();
    assert_eq!(edited.project_name, "改后项目");
    assert_eq!(edited.revision, 2);

    // 状态 / 阶段推进：版本号 2 → 3。
    let affected = repo
        .apply_state(
            "proj-1",
            2,
            ProjectStatus::PendingPlanning,
            ProjectStage::Topics,
            None,
            "2027-01-01T01:00:00Z",
        )
        .await
        .expect("apply state");
    assert_eq!(affected, 1);
    let advanced = repo.find_by_id("proj-1").await.expect("find").unwrap();
    assert_eq!(advanced.project_status, ProjectStatus::PendingPlanning);
    assert_eq!(advanced.current_stage, ProjectStage::Topics);
    assert_eq!(advanced.revision, 3);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn stale_revision_affects_zero_rows() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    let repo = SqliteProjectRepository::new(pool.clone());
    repo.create(&sample_project(
        "proj-1",
        ProjectStatus::Inspiration,
        ProjectStage::Overview,
    ))
    .await
    .expect("create");

    let mut updated = sample_project("proj-1", ProjectStatus::Inspiration, ProjectStage::Overview);
    updated.revision = 2;
    let affected = repo.update(&updated, 99).await.expect("update");
    assert_eq!(affected, 0);

    let affected = repo
        .apply_state(
            "proj-1",
            99,
            ProjectStatus::PendingPlanning,
            ProjectStage::Topics,
            None,
            "now",
        )
        .await
        .expect("apply state");
    assert_eq!(affected, 0);

    let affected = repo.archive("proj-1", 99, "now").await.expect("archive");
    assert_eq!(affected, 0);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn duplicate_project_code_is_conflict() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    let repo = SqliteProjectRepository::new(pool.clone());
    repo.create(&sample_project(
        "proj-1",
        ProjectStatus::Inspiration,
        ProjectStage::Overview,
    ))
    .await
    .expect("first create");
    let mut second = sample_project("proj-2", ProjectStatus::Inspiration, ProjectStage::Overview);
    second.project_code = "code-proj-1".to_owned();
    let err = repo
        .create(&second)
        .await
        .expect_err("duplicate code must fail");
    assert_eq!(err.code, "CONFLICT");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn project_with_unknown_account_maps_foreign_key_violation() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let repo = SqliteProjectRepository::new(pool.clone());
    let mut project = sample_project("proj-1", ProjectStatus::Inspiration, ProjectStage::Overview);
    project.creator_account_id = "no-such".to_owned();
    let err = repo
        .create(&project)
        .await
        .expect_err("FK violation must fail");
    assert_eq!(err.code, "PRECONDITION_FAILED");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn task_and_note_roundtrip_by_project() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    let project_repo = SqliteProjectRepository::new(pool.clone());
    project_repo
        .create(&sample_project(
            "proj-1",
            ProjectStatus::Inspiration,
            ProjectStage::Overview,
        ))
        .await
        .expect("create project");

    let task_repo = SqliteProjectTaskRepository::new(pool.clone());
    let task = ProjectTask {
        id: "task-1".to_owned(),
        project_id: "proj-1".to_owned(),
        task_name: "写大纲".to_owned(),
        task_type: None,
        task_status: domain::project::ProjectTaskStatus::Pending,
        priority: Some("high".to_owned()),
        due_at: None,
        assigned_to: None,
        created_at: "2027-01-01T00:00:00Z".to_owned(),
        updated_at: "2027-01-01T00:00:00Z".to_owned(),
        deleted_at: None,
    };
    task_repo.create(&task).await.expect("create task");

    let note_repo = SqliteProjectNoteRepository::new(pool.clone());
    let note = ProjectNote {
        id: "note-1".to_owned(),
        project_id: "proj-1".to_owned(),
        content: "选题灵感".to_owned(),
        note_type: None,
        created_by: None,
        created_at: "2027-01-01T00:00:00Z".to_owned(),
        deleted_at: None,
    };
    note_repo.create(&note).await.expect("create note");

    let tasks = task_repo
        .list_by_project("proj-1")
        .await
        .expect("list tasks");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, "task-1");
    let notes = note_repo
        .list_by_project("proj-1")
        .await
        .expect("list notes");
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].id, "note-1");

    // 任务状态更新。
    let mut updated_task = tasks[0].clone();
    updated_task.task_status = domain::project::ProjectTaskStatus::InProgress;
    let affected = task_repo.update(&updated_task).await.expect("update task");
    assert_eq!(affected, 1);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn tag_and_relation_repos_append_and_list() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    sqlx::query("INSERT INTO tags (id, tag_code, tag_name, status, created_at, updated_at) VALUES (?, ?, ?, 'active', 'now', 'now')")
        .bind("tag-1")
        .bind("vlog")
        .bind("vlog")
        .execute(&pool)
        .await
        .expect("seed tag");

    let project_repo = SqliteProjectRepository::new(pool.clone());
    project_repo
        .create(&sample_project(
            "proj-1",
            ProjectStatus::Inspiration,
            ProjectStage::Overview,
        ))
        .await
        .expect("create project 1");
    project_repo
        .create(&sample_project(
            "proj-2",
            ProjectStatus::Inspiration,
            ProjectStage::Overview,
        ))
        .await
        .expect("create project 2");

    let rel_repo = SqliteProjectRelationRepository::new(pool.clone());
    rel_repo
        .add_tag(&ProjectTag {
            id: "ptag-1".to_owned(),
            project_id: "proj-1".to_owned(),
            tag_id: "tag-1".to_owned(),
        })
        .await
        .expect("add tag");
    rel_repo
        .add_relation(&ProjectRelation {
            id: "rel-1".to_owned(),
            source_project_id: "proj-1".to_owned(),
            target_project_id: "proj-2".to_owned(),
            relation_type: "series".to_owned(),
        })
        .await
        .expect("add relation");

    let tags = rel_repo.list_tags("proj-1").await.expect("list tags");
    assert_eq!(tags.len(), 1);
    let relations = rel_repo
        .list_relations("proj-1")
        .await
        .expect("list relations");
    assert_eq!(relations.len(), 1);
    let reverse = rel_repo
        .list_relations("proj-2")
        .await
        .expect("reverse list");
    assert_eq!(reverse.len(), 1);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn list_filters_by_status_and_stage() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    let repo = SqliteProjectRepository::new(pool.clone());
    repo.create(&sample_project(
        "proj-1",
        ProjectStatus::Inspiration,
        ProjectStage::Overview,
    ))
    .await
    .expect("create project");

    let page = PageRequest {
        page: Some(1),
        page_size: Some(10),
        sort_by: None,
        sort_order: None,
    }
    .validated(&TraceId::generate())
    .expect("page");

    let active = repo
        .list(
            &ProjectListQuery {
                creator_account_id: None,
                platform_id: None,
                project_status: Some(ProjectStatus::Inspiration),
                stage: None,
            },
            &page,
        )
        .await
        .expect("list");
    assert_eq!(active.total, 1);

    let archived = repo
        .list(
            &ProjectListQuery {
                creator_account_id: None,
                platform_id: None,
                project_status: Some(ProjectStatus::Archived),
                stage: None,
            },
            &page,
        )
        .await
        .expect("list");
    assert_eq!(archived.total, 0);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn audit_repo_persists_project_entry_with_trace_id() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let audit = SqliteAuditRepository::new(pool.clone());
    let trace = TraceId::generate();
    let entry = AuditEntry::new(
        ActorType::User,
        "project.create",
        "content_project",
        OperationStatus::Success,
        None,
        Some(serde_json::json!({ "id": "proj-1", "project_name": "测试项目" })),
    )
    .with_resource_id("proj-1")
    .with_trace_id(trace.as_str());

    audit.record(entry).await.expect("record audit");

    let row: Option<(String, String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT action_type, resource_type, resource_id, trace_id FROM audit_logs")
            .fetch_optional(&pool)
            .await
            .expect("query audit");
    let (action, resource_type, resource_id, persisted_trace) = row.expect("audit row exists");
    assert_eq!(action, "project.create");
    assert_eq!(resource_type, "content_project");
    assert_eq!(resource_id.as_deref(), Some("proj-1"));
    assert_eq!(persisted_trace.as_deref(), Some(trace.as_str()));

    // 复用同一审计适配器写入项目域备注审计。
    let missing = audit
        .record(AuditEntry::new(
            ActorType::User,
            "project.note.create",
            "content_project",
            OperationStatus::Success,
            None,
            None,
        ))
        .await;
    assert!(missing.is_ok());

    drop(pool);
    cleanup(&path);
}
