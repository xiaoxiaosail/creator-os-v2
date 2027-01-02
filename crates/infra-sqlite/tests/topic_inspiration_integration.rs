//! W2-03 灵感 / 选题域 SQLite 契约测试（临时库）。
//!
//! 覆盖任务卡 §6：灵感→选题→项目链路、来源关联保留、多对多关系，以及来源 /
//! 评分关联与灵感↔选题关联的追加与回读。

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use application::{
    ConvertInspirationInput, ConvertTopicToProjectInput, CreateInspirationInput,
    InspirationService, LinkTopicProjectInput, TopicService, UnlinkTopicProjectInput,
};
use domain::project::ProjectRepository;
use domain::topic::{
    InspirationRepository, InspirationTopicLink, TopicEvaluation, TopicListQuery, TopicProjectLink,
    TopicRepository, TopicSource,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::project::SqliteProjectRepository;
use infra_sqlite::topic::{SqliteInspirationRepository, SqliteTopicRepository};
use shared::error::ErrorCode;
use shared::pagination::{PageRequest, ValidatedPage};
use shared::trace::TraceId;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-03-{}.db", Uuid::new_v4()));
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

#[tokio::test]
async fn migration_creates_topic_tables() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "inspirations",
        "topics",
        "topic_sources",
        "topic_projects",
        "topic_evaluations",
        "inspiration_topic_links",
    ] {
        assert!(table_exists(&pool, table).await, "missing table: {table}");
    }

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn inspiration_to_topic_to_project_chain_preserves_links() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    let inspiration_repo = SqliteInspirationRepository::new(pool.clone());
    let topic_repo = SqliteTopicRepository::new(pool.clone());
    let project_repo_for_service = SqliteProjectRepository::new(pool.clone());
    let project_repo_for_check = SqliteProjectRepository::new(pool.clone());
    let audit_repo = SqliteAuditRepository::new(pool.clone());

    let inspiration_service = InspirationService::new(inspiration_repo.clone(), audit_repo.clone());
    let topic_service = TopicService::new(
        topic_repo.clone(),
        inspiration_repo.clone(),
        project_repo_for_service,
        audit_repo.clone(),
    );

    let trace = TraceId::generate();

    // 1. 创建灵感。
    let inspiration = inspiration_service
        .create(
            CreateInspirationInput {
                title: "外墙板施工 vlog 灵感".to_owned(),
                content: Some("记录真实施工过程".to_owned()),
                source_type: Some("wechat".to_owned()),
                source_url: None,
                captured_at: None,
            },
            &trace,
        )
        .await
        .expect("create inspiration");

    // 2. 灵感转选题（原灵感保留，关联写入 inspiration_topic_links）。
    let topic = topic_service
        .convert_inspiration(
            ConvertInspirationInput {
                inspiration_id: inspiration.id.clone(),
                title: None,
                core_angle: None,
            },
            &trace,
        )
        .await
        .expect("convert inspiration to topic");

    // 3. 选题转项目（原选题保留，关联写入 topic_projects）。
    let project = topic_service
        .convert_to_project(
            ConvertTopicToProjectInput {
                topic_id: topic.id.clone(),
                project_name: None,
                creator_account_id: "acc-1".to_owned(),
                platform_id: "plat-1".to_owned(),
            },
            &trace,
        )
        .await
        .expect("convert topic to project");

    // 原灵感仍保留。
    let retained = inspiration_repo
        .find_by_id(&inspiration.id)
        .await
        .expect("find inspiration")
        .expect("inspiration retained");
    assert_eq!(retained.title, inspiration.title);

    // 灵感↔选题关联保留。
    let inspiration_links = topic_repo
        .list_inspiration_links(&topic.id)
        .await
        .expect("list inspiration links");
    assert_eq!(inspiration_links.len(), 1);
    assert_eq!(inspiration_links[0].inspiration_id, inspiration.id);
    assert_eq!(inspiration_links[0].topic_id, topic.id);

    // 选题↔项目关联保留。
    let project_links = topic_repo
        .list_project_links(&topic.id)
        .await
        .expect("list project links");
    assert_eq!(project_links.len(), 1);
    assert_eq!(project_links[0].project_id, project.id);

    // 生成的项目真实落库。
    let persisted_project = project_repo_for_check
        .find_by_id(&project.id)
        .await
        .expect("find project")
        .expect("project persisted");
    assert_eq!(persisted_project.project_name, project.project_name);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn source_and_evaluation_links_roundtrip() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let topic_repo = SqliteTopicRepository::new(pool.clone());

    let now = "2027-01-01T00:00:00Z".to_owned();
    topic_repo
        .create(&domain::topic::Topic {
            id: "topic-1".to_owned(),
            title: "测试选题".to_owned(),
            core_angle: None,
            target_audience: None,
            audience_need: None,
            content_value: None,
            differentiation: None,
            content_type: None,
            marketing_goal: None,
            priority: None,
            topic_status: domain::topic::TopicStatus::PendingFiltering,
            revision: 1,
            created_at: now.clone(),
            updated_at: now.clone(),
            archived_at: None,
            deleted_at: None,
        })
        .await
        .expect("create topic");

    let source = TopicSource {
        id: "src-1".to_owned(),
        topic_id: "topic-1".to_owned(),
        source_type: Some("wechat".to_owned()),
        source_reference: Some("公众号文章".to_owned()),
        description: Some("来源说明".to_owned()),
    };
    topic_repo.add_source(&source).await.expect("add source");

    let evaluation = TopicEvaluation {
        id: "eval-1".to_owned(),
        topic_id: "topic-1".to_owned(),
        scoring_run_id: Some("run-1".to_owned()),
        evaluation_status: Some("pending".to_owned()),
        created_at: now,
    };
    topic_repo
        .add_evaluation(&evaluation)
        .await
        .expect("add evaluation");

    let sources = topic_repo
        .list_sources("topic-1")
        .await
        .expect("list sources");
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].id, "src-1");

    let evaluations = topic_repo
        .list_evaluations("topic-1")
        .await
        .expect("list evaluations");
    assert_eq!(evaluations.len(), 1);
    assert_eq!(evaluations[0].id, "eval-1");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn many_to_many_topic_project_links() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    // 项目侧先落库（topic_projects.project_id 外键引用 content_projects）。
    for project_id in ["proj-1", "proj-2"] {
        sqlx::query(
            "INSERT INTO content_projects (id, project_code, project_name, creator_account_id, platform_id, project_status, current_stage, revision, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, 'inspiration', 'overview', 1, '2027-01-01T00:00:00Z', '2027-01-01T00:00:00Z')",
        )
        .bind(project_id)
        .bind(format!("code-{project_id}"))
        .bind("测试项目".to_owned())
        .bind("acc-1")
        .bind("plat-1")
        .execute(&pool)
        .await
        .expect("seed project");
    }

    let topic_repo = SqliteTopicRepository::new(pool.clone());
    let now = "2027-01-01T00:00:00Z".to_owned();

    for id in ["topic-a", "topic-b"] {
        topic_repo
            .create(&domain::topic::Topic {
                id: id.to_owned(),
                title: format!("选题 {id}"),
                core_angle: None,
                target_audience: None,
                audience_need: None,
                content_value: None,
                differentiation: None,
                content_type: None,
                marketing_goal: None,
                priority: None,
                topic_status: domain::topic::TopicStatus::PendingFiltering,
                revision: 1,
                created_at: now.clone(),
                updated_at: now.clone(),
                archived_at: None,
                deleted_at: None,
            })
            .await
            .expect("create topic");
    }

    // 选题 A 关联项目 1 与项目 2；选题 B 关联项目 1。
    topic_repo
        .add_project_link(&TopicProjectLink {
            id: "link-a1".to_owned(),
            topic_id: "topic-a".to_owned(),
            project_id: "proj-1".to_owned(),
            relation_type: "converted".to_owned(),
        })
        .await
        .expect("add link a1");
    topic_repo
        .add_project_link(&TopicProjectLink {
            id: "link-a2".to_owned(),
            topic_id: "topic-a".to_owned(),
            project_id: "proj-2".to_owned(),
            relation_type: "converted".to_owned(),
        })
        .await
        .expect("add link a2");
    topic_repo
        .add_project_link(&TopicProjectLink {
            id: "link-b1".to_owned(),
            topic_id: "topic-b".to_owned(),
            project_id: "proj-1".to_owned(),
            relation_type: "converted".to_owned(),
        })
        .await
        .expect("add link b1");

    let a_links = topic_repo
        .list_project_links("topic-a")
        .await
        .expect("list links a");
    assert_eq!(a_links.len(), 2);
    let b_links = topic_repo
        .list_project_links("topic-b")
        .await
        .expect("list links b");
    assert_eq!(b_links.len(), 1);

    // 双向关联：项目 1 同时挂在选题 A 与选题 B 下。
    let a_project_ids: Vec<&str> = a_links.iter().map(|l| l.project_id.as_str()).collect();
    assert!(a_project_ids.contains(&"proj-1"));
    assert!(a_project_ids.contains(&"proj-2"));

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn inspiration_link_repository_roundtrip() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let inspiration_repo = SqliteInspirationRepository::new(pool.clone());
    let topic_repo = SqliteTopicRepository::new(pool.clone());

    let inspiration = domain::topic::Inspiration {
        id: "insp-1".to_owned(),
        title: "灵感标题".to_owned(),
        content: None,
        source_type: None,
        source_url: None,
        captured_at: None,
        revision: 1,
        created_at: "2027-01-01T00:00:00Z".to_owned(),
        archived_at: None,
        deleted_at: None,
    };
    inspiration_repo
        .create(&inspiration)
        .await
        .expect("create inspiration");

    let now = "2027-01-01T00:00:00Z".to_owned();
    topic_repo
        .create(&domain::topic::Topic {
            id: "topic-1".to_owned(),
            title: "选题".to_owned(),
            core_angle: None,
            target_audience: None,
            audience_need: None,
            content_value: None,
            differentiation: None,
            content_type: None,
            marketing_goal: None,
            priority: None,
            topic_status: domain::topic::TopicStatus::PendingFiltering,
            revision: 1,
            created_at: now.clone(),
            updated_at: now.clone(),
            archived_at: None,
            deleted_at: None,
        })
        .await
        .expect("create topic");

    let link = InspirationTopicLink {
        id: "link-1".to_owned(),
        inspiration_id: "insp-1".to_owned(),
        topic_id: "topic-1".to_owned(),
        relation_type: "converted".to_owned(),
        created_at: now,
    };
    topic_repo
        .add_inspiration_link(&link)
        .await
        .expect("add inspiration link");

    let links = topic_repo
        .list_inspiration_links("topic-1")
        .await
        .expect("list inspiration links");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].inspiration_id, "insp-1");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn topic_project_link_add_remove_and_filter() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_and_account(&pool).await;

    sqlx::query(
        "INSERT INTO content_projects (id, project_code, project_name, creator_account_id, platform_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .bind("proj-1")
    .bind("P-1")
    .bind("项目一")
    .bind("acc-1")
    .bind("plat-1")
    .execute(&pool)
    .await
    .expect("seed project");
    sqlx::query(
        "INSERT INTO topics (id, title, created_at, updated_at) VALUES (?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .bind("topic-1")
    .bind("选题一")
    .execute(&pool)
    .await
    .expect("seed topic");

    let topic_repo = SqliteTopicRepository::new(pool.clone());
    let inspiration_repo = SqliteInspirationRepository::new(pool.clone());
    let project_repo = SqliteProjectRepository::new(pool.clone());
    let audit_repo = SqliteAuditRepository::new(pool.clone());
    let service = TopicService::new(topic_repo, inspiration_repo, project_repo, audit_repo);
    let trace = TraceId::generate();
    let page: ValidatedPage = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    }
    .validated(&trace)
    .expect("valid page");

    let link = service
        .link_project(
            LinkTopicProjectInput {
                topic_id: "topic-1".to_owned(),
                project_id: "proj-1".to_owned(),
                relation_type: None,
            },
            &trace,
        )
        .await
        .expect("link topic to project");
    assert_eq!(link.topic_id, "topic-1");
    assert_eq!(link.project_id, "proj-1");
    assert_eq!(link.relation_type, "linked");

    let filtered = service
        .list(
            &TopicListQuery {
                topic_status: None,
                priority: None,
                content_type: None,
                project_id: Some("proj-1".to_owned()),
            },
            &page,
        )
        .await
        .expect("list by project");
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].id, "topic-1");

    service
        .unlink_project(
            UnlinkTopicProjectInput {
                topic_id: "topic-1".to_owned(),
                project_id: "proj-1".to_owned(),
            },
            &trace,
        )
        .await
        .expect("unlink topic from project");

    let filtered_after = service
        .list(
            &TopicListQuery {
                topic_status: None,
                priority: None,
                content_type: None,
                project_id: Some("proj-1".to_owned()),
            },
            &page,
        )
        .await
        .expect("list by project after unlink");
    assert_eq!(filtered_after.total, 0);

    let missing = service
        .unlink_project(
            UnlinkTopicProjectInput {
                topic_id: "topic-1".to_owned(),
                project_id: "proj-1".to_owned(),
            },
            &trace,
        )
        .await;
    assert!(missing.is_err());
    assert_eq!(
        missing.expect_err("second unlink must fail").code,
        ErrorCode::NOT_FOUND.code
    );

    drop(pool);
    cleanup(&path);
}
