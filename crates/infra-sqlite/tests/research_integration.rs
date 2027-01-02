//! W2-07 研究域 SQLite 契约测试（临时库）。
//!
//! 覆盖任务卡 §6：研究任务七态、证据分级（A/B/C）与 AI 推断不得标 A、主张与
//! 主张-证据关联回读、报告版本创建与恢复为新版本（历史版本不覆盖）、选题↔研究关联。

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use application::{
    ClaimEvidenceLinkService, CreateClaimEvidenceLinkInput, CreateResearchClaimInput,
    CreateResearchEvidenceInput, CreateResearchReportInput, CreateResearchSourceInput,
    CreateResearchTaskInput, ResearchClaimService, ResearchEvidenceService, ResearchLinkService,
    ResearchReportService, ResearchSourceService, ResearchTaskService, RestoreReportVersionInput,
    TopicResearchLinkInput, UnlinkClaimEvidenceInput,
};
use domain::research::{
    EvidenceGrade, ResearchEvidenceListQuery, ResearchReportListQuery, ResearchSourceListQuery,
    ResearchTaskListQuery,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::project::SqliteProjectRepository;
use infra_sqlite::research::{
    SqliteClaimEvidenceLinkRepository, SqliteResearchClaimRepository,
    SqliteResearchEvidenceRepository, SqliteResearchReportRepository,
    SqliteResearchSourceRepository, SqliteResearchTaskRepository,
    SqliteTopicResearchLinkRepository,
};
use infra_sqlite::topic::SqliteTopicRepository;
use shared::error::ErrorCode;
use shared::pagination::{PageRequest, ValidatedPage};
use shared::trace::TraceId;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-07-{}.db", Uuid::new_v4()));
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

async fn seed_platform_account_project_topic(pool: &SqlitePool) {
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
    sqlx::query(
        "INSERT INTO content_projects (id, project_code, project_name, creator_account_id, platform_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .bind("proj-1")
    .bind("P-1")
    .bind("第一条视频")
    .bind("acc-1")
    .bind("plat-1")
    .execute(pool)
    .await
    .expect("seed project");
    sqlx::query(
        "INSERT INTO topics (id, title, created_at, updated_at) VALUES (?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
        .bind("topic-1")
        .bind("研究关联选题")
        .execute(pool)
        .await
        .expect("seed topic");
}

fn validated_page(trace: &TraceId) -> ValidatedPage {
    PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    }
    .validated(trace)
    .expect("validate page")
}

#[tokio::test]
async fn migration_creates_research_tables() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "research_tasks",
        "research_sources",
        "research_claims",
        "research_evidence",
        "claim_evidence_links",
        "research_reports",
        "research_report_versions",
        "topic_research_links",
    ] {
        assert!(table_exists(&pool, table).await, "missing table: {table}");
    }

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn task_source_evidence_claim_link_roundtrip() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_account_project_topic(&pool).await;

    let task_repo = SqliteResearchTaskRepository::new(pool.clone());
    let project_repo = SqliteProjectRepository::new(pool.clone());
    let source_repo = SqliteResearchSourceRepository::new(pool.clone());
    let claim_repo = SqliteResearchClaimRepository::new(pool.clone());
    let evidence_repo = SqliteResearchEvidenceRepository::new(pool.clone());
    let link_repo = SqliteClaimEvidenceLinkRepository::new(pool.clone());
    let audit_repo = SqliteAuditRepository::new(pool.clone());

    let task_service =
        ResearchTaskService::new(task_repo.clone(), project_repo, audit_repo.clone());
    let source_service =
        ResearchSourceService::new(source_repo.clone(), task_repo.clone(), audit_repo.clone());
    let evidence_service = ResearchEvidenceService::new(
        evidence_repo.clone(),
        source_repo.clone(),
        audit_repo.clone(),
    );
    let claim_service =
        ResearchClaimService::new(claim_repo.clone(), task_repo, audit_repo.clone());
    let link_service =
        ClaimEvidenceLinkService::new(link_repo, claim_repo, evidence_repo, audit_repo);

    let trace = TraceId::generate();

    let task = task_service
        .create(
            CreateResearchTaskInput {
                project_id: "proj-1".to_owned(),
                title: "外墙板市场调研".to_owned(),
                research_question: Some("本地需求如何？".to_owned()),
                objective: None,
                scope: None,
            },
            &trace,
        )
        .await
        .expect("create research task");
    assert_eq!(
        task.task_status,
        domain::research::ResearchTaskStatus::PendingResearch
    );

    let source = source_service
        .create(
            CreateResearchSourceInput {
                research_task_id: task.id.clone(),
                source_type: Some("industry".to_owned()),
                title: "行业研究报告".to_owned(),
                author: None,
                publisher: None,
                publication_date: None,
                source_url: None,
                doi: None,
                isbn: None,
                document_asset_id: None,
                source_status: None,
            },
            &trace,
        )
        .await
        .expect("create research source");

    // A/B/C 三级证据均可落库（非 AI 来源）。
    for grade in ["A", "B", "C"] {
        let evidence = evidence_service
            .create(
                CreateResearchEvidenceInput {
                    research_source_id: source.id.clone(),
                    evidence_grade: grade.to_owned(),
                    methodology: None,
                    sample_description: None,
                    applicable_scope: None,
                    limitations: None,
                    verification_status: None,
                },
                &trace,
            )
            .await
            .expect("create evidence grade");
        assert_eq!(evidence.evidence_grade.as_str(), grade);
    }

    let claim = claim_service
        .create(
            CreateResearchClaimInput {
                research_task_id: task.id.clone(),
                claim_text: "本地外墙板需求稳定".to_owned(),
                confidence_level: None,
                limitations: None,
            },
            &trace,
        )
        .await
        .expect("create claim");

    let evidence_page = evidence_service
        .list(
            &ResearchEvidenceListQuery {
                research_source_id: Some(source.id.clone()),
                evidence_grade: Some(EvidenceGrade::B),
            },
            &validated_page(&trace),
        )
        .await
        .expect("list B-grade evidence");
    assert_eq!(evidence_page.total, 1);
    let evidence_b = evidence_page.items[0].clone();

    let link = link_service
        .add(
            CreateClaimEvidenceLinkInput {
                claim_id: claim.id.clone(),
                evidence_id: evidence_b.id.clone(),
                support_type: "supports".to_owned(),
                relevance_note: None,
            },
            &trace,
        )
        .await
        .expect("link claim and evidence");

    let linked = link_service
        .list_by_claim(&claim.id)
        .await
        .expect("list links by claim");
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].id, link.id);
    assert_eq!(linked[0].evidence_id, evidence_b.id);

    // 移除主张-证据关联；再次移除返回 NOT_FOUND。
    link_service
        .unlink(
            UnlinkClaimEvidenceInput {
                claim_id: claim.id.clone(),
                evidence_id: evidence_b.id.clone(),
            },
            &trace,
        )
        .await
        .expect("unlink claim and evidence");
    let linked_after = link_service
        .list_by_claim(&claim.id)
        .await
        .expect("list links after unlink");
    assert!(linked_after.is_empty());
    let missing = link_service
        .unlink(
            UnlinkClaimEvidenceInput {
                claim_id: claim.id.clone(),
                evidence_id: evidence_b.id.clone(),
            },
            &trace,
        )
        .await;
    assert!(missing.is_err());
    assert_eq!(
        missing.expect_err("second unlink must fail").code,
        ErrorCode::NOT_FOUND.code
    );

    // AI 来源不得标记为 A 级证据（docs/15 §3.2）。
    let ai_source = source_service
        .create(
            CreateResearchSourceInput {
                research_task_id: task.id.clone(),
                source_type: Some("ai_generated".to_owned()),
                title: "AI 推断资料".to_owned(),
                author: None,
                publisher: None,
                publication_date: None,
                source_url: None,
                doi: None,
                isbn: None,
                document_asset_id: None,
                source_status: None,
            },
            &trace,
        )
        .await
        .expect("create ai source");
    let ai_evidence = evidence_service
        .create(
            CreateResearchEvidenceInput {
                research_source_id: ai_source.id,
                evidence_grade: "A".to_owned(),
                methodology: None,
                sample_description: None,
                applicable_scope: None,
                limitations: None,
                verification_status: None,
            },
            &trace,
        )
        .await;
    assert!(ai_evidence.is_err());

    // 列表过滤回读。
    let task_page = task_service
        .list(
            &ResearchTaskListQuery {
                project_id: Some("proj-1".to_owned()),
                task_status: None,
            },
            &validated_page(&trace),
        )
        .await
        .expect("list tasks");
    assert_eq!(task_page.total, 1);

    let source_page = source_service
        .list(
            &ResearchSourceListQuery {
                research_task_id: Some(task.id.clone()),
            },
            &validated_page(&trace),
        )
        .await
        .expect("list sources");
    assert_eq!(source_page.total, 2);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn report_version_create_and_restore_as_new_version() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform_account_project_topic(&pool).await;

    let task_repo = SqliteResearchTaskRepository::new(pool.clone());
    let project_repo = SqliteProjectRepository::new(pool.clone());
    let report_repo = SqliteResearchReportRepository::new(pool.clone());
    let topic_repo = SqliteTopicRepository::new(pool.clone());
    let topic_link_repo = SqliteTopicResearchLinkRepository::new(pool.clone());
    let audit_repo = SqliteAuditRepository::new(pool.clone());

    let task_service =
        ResearchTaskService::new(task_repo.clone(), project_repo, audit_repo.clone());
    let report_service =
        ResearchReportService::new(report_repo.clone(), task_repo.clone(), audit_repo.clone());
    let link_service = ResearchLinkService::new(
        topic_repo,
        task_repo,
        report_repo,
        topic_link_repo,
        audit_repo,
    );

    let trace = TraceId::generate();

    let task = task_service
        .create(
            CreateResearchTaskInput {
                project_id: "proj-1".to_owned(),
                title: "报告版本调研".to_owned(),
                research_question: None,
                objective: None,
                scope: None,
            },
            &trace,
        )
        .await
        .expect("create task");

    let report = report_service
        .create(
            CreateResearchReportInput {
                research_task_id: task.id.clone(),
                title: "首版报告".to_owned(),
                content: "第一版正文".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create report");

    let versions = report_service
        .list_versions(&report.id)
        .await
        .expect("list versions");
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].version_number, 1);
    assert_eq!(versions[0].content, "第一版正文");

    // 恢复为新版本：复制内容、版本号递增、记录恢复来源；历史版本保留不覆盖。
    let restored = report_service
        .restore_version(
            RestoreReportVersionInput {
                id: report.id.clone(),
                source_version_id: versions[0].id.clone(),
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("restore new version");
    assert_eq!(restored.version_number, 2);
    assert_eq!(restored.content, "第一版正文");
    assert_eq!(
        restored.restored_from_version_id,
        Some(versions[0].id.clone())
    );

    let versions_after = report_service
        .list_versions(&report.id)
        .await
        .expect("list versions after restore");
    assert_eq!(versions_after.len(), 2);
    assert_eq!(versions_after[0].id, versions[0].id);
    assert_eq!(versions_after[1].id, restored.id);

    // 版本只读回读：历史版本与新版本均可按 id 读取，历史版本内容未被覆盖。
    let first = report_service
        .find_version(&versions[0].id, &trace)
        .await
        .expect("find version 1")
        .expect("version 1 present");
    assert_eq!(first.content, "第一版正文");
    let restored_read = report_service
        .find_version(&restored.id, &trace)
        .await
        .expect("find restored version")
        .expect("restored version present");
    assert_eq!(restored_read.version_number, 2);

    let report_page = report_service
        .list(&ResearchReportListQuery::default(), &validated_page(&trace))
        .await
        .expect("list reports");
    assert_eq!(report_page.total, 1);

    // 选题 ↔ 研究任务关联落库并回读。
    let link = link_service
        .link(
            TopicResearchLinkInput {
                topic_id: "topic-1".to_owned(),
                research_task_id: Some(task.id.clone()),
                research_report_id: Some(report.id.clone()),
                relation_type: None,
            },
            &trace,
        )
        .await
        .expect("link topic to research");
    assert_eq!(link.relation_type, "linked");

    drop(pool);
    cleanup(&path);
}
