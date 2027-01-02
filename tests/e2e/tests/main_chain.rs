//! W8-03 P0 主链路端到端集成测试（docs/22 §9.1 主链路）。
//!
//! 链路：项目创建 → 选题 → 研究任务 / 资料 / 证据 / 报告 → 素材导入 → 文案版本 →
//! 分镜版本 → 制作记录。每个用例使用独立临时 SQLite 库与临时文件目录，合成数据
//! （来源标记 `test_fixture`），不连接真实 Provider / MCP 收费 API。
//!
//! 未在 main 落地的段（发布记录 / 观测 / 复盘报告、评分 / 预测、运营分析、知识库、
//! 商业线索等 P1/P2 模块）不在本用例引用；缺口与归口见
//! `team/W8-测试与质量工程师/feedback/W8-03.md`。

use std::path::{Path, PathBuf};

use application::{
    CreateProductionInput, CreateProjectInput, CreateResearchEvidenceInput,
    CreateResearchReportInput, CreateResearchSourceInput, CreateResearchTaskInput,
    CreateScriptInput, CreateStoryboardInput, CreateTopicInput, ImportService, ProductionService,
    ProjectService, ResearchEvidenceService, ResearchReportService, ResearchSourceService,
    ResearchTaskService, ScriptService, StoryboardService, TopicService,
};
use domain::asset::AssetRepository;
use domain::script::ScriptVersionSource;
use infra_sqlite::asset::{SqliteAssetRepository, SqliteStorageRootRepository};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::import_job::SqliteImportJobRepository;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::production::SqliteProductionRepository;
use infra_sqlite::project::{
    SqliteProjectNoteRepository, SqliteProjectRepository, SqliteProjectTaskRepository,
};
use infra_sqlite::repository::outbox::SqliteOutboxRepository;
use infra_sqlite::research::{
    SqliteResearchEvidenceRepository, SqliteResearchReportRepository,
    SqliteResearchSourceRepository, SqliteResearchTaskRepository,
};
use infra_sqlite::script::SqliteScriptRepository;
use infra_sqlite::storyboard::SqliteStoryboardRepository;
use infra_sqlite::topic::{SqliteInspirationRepository, SqliteTopicRepository};
use infra_storage::LocalFsAdapter;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w8-03-{}.db", Uuid::new_v4()));
    path
}

fn temp_dir(label: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w8-03-{}-{}", label, Uuid::new_v4()));
    path
}

fn cleanup_db(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.to_path_buf();
        file.set_extension(format!("db{suffix}"));
        let _ = std::fs::remove_file(file);
    }
}

async fn apply_migrations(path: &Path) -> SqlitePool {
    let pool = connect(path).await.expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations on empty database");
    pool
}

async fn seed_platform_and_account(pool: &SqlitePool) {
    sqlx::query(
        "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
         VALUES (?, ?, ?, 'video', 'active')",
    )
    .bind("plat-w8-03")
    .bind("douyin")
    .bind("抖音（合成夹具）")
    .execute(pool)
    .await
    .expect("seed platform");
    sqlx::query(
        "INSERT INTO creator_accounts (id, name, platform_id, status) VALUES (?, ?, ?, 'active')",
    )
    .bind("acc-w8-03")
    .bind("合成夹具账号")
    .bind("plat-w8-03")
    .execute(pool)
    .await
    .expect("seed account");
}

#[tokio::test]
async fn main_chain_project_to_production_links_every_segment() {
    let db_path = temp_db_path();
    let pool = apply_migrations(&db_path).await;
    seed_platform_and_account(&pool).await;

    let root_dir = temp_dir("root");
    let src_dir = temp_dir("src");
    std::fs::create_dir_all(&root_dir).expect("create storage root dir");
    std::fs::create_dir_all(&src_dir).expect("create source dir");

    let trace = TraceId::generate();
    let audit = SqliteAuditRepository::new(pool.clone());

    // 仓储装配（测试专用，真实 SQLite 适配器；生产代码经 domain 端口解耦）。
    // 项目仓储未实现 Clone，各服务按需从连接池单独构造。
    let research_task_repo = SqliteResearchTaskRepository::new(pool.clone());
    let source_repo = SqliteResearchSourceRepository::new(pool.clone());
    let evidence_repo = SqliteResearchEvidenceRepository::new(pool.clone());
    let report_repo = SqliteResearchReportRepository::new(pool.clone());
    let script_repo = SqliteScriptRepository::new(pool.clone());
    let storyboard_repo = SqliteStoryboardRepository::new(pool.clone());
    let prod_repo = SqliteProductionRepository::new(pool.clone());
    let asset_repo = SqliteAssetRepository::new(pool.clone());
    let root_repo = SqliteStorageRootRepository::new(pool.clone());
    let import_repo = SqliteImportJobRepository::new(pool.clone());
    let outbox_repo = SqliteOutboxRepository::new(pool.clone());

    let project_service = ProjectService::new(
        SqliteProjectRepository::new(pool.clone()),
        SqliteProjectTaskRepository::new(pool.clone()),
        SqliteProjectNoteRepository::new(pool.clone()),
        audit.clone(),
    );
    let topic_service = TopicService::new(
        SqliteTopicRepository::new(pool.clone()),
        SqliteInspirationRepository::new(pool.clone()),
        SqliteProjectRepository::new(pool.clone()),
        audit.clone(),
    );
    let research_task_service = ResearchTaskService::new(
        research_task_repo.clone(),
        SqliteProjectRepository::new(pool.clone()),
        audit.clone(),
    );
    let source_service = ResearchSourceService::new(
        source_repo.clone(),
        research_task_repo.clone(),
        audit.clone(),
    );
    let evidence_service =
        ResearchEvidenceService::new(evidence_repo, source_repo.clone(), audit.clone());
    let report_service =
        ResearchReportService::new(report_repo, research_task_repo.clone(), audit.clone());
    let script_service = ScriptService::new(
        script_repo.clone(),
        SqliteProjectRepository::new(pool.clone()),
        audit.clone(),
    );
    let storyboard_service = StoryboardService::new(
        storyboard_repo,
        SqliteProjectRepository::new(pool.clone()),
        script_repo.clone(),
        audit.clone(),
    );
    let production_service = ProductionService::new(
        prod_repo,
        SqliteProjectRepository::new(pool.clone()),
        asset_repo.clone(),
        audit.clone(),
    );
    let import_service = ImportService::new(
        import_repo,
        asset_repo.clone(),
        root_repo,
        LocalFsAdapter::new(),
        outbox_repo,
        audit.clone(),
    );

    // 1. 项目创建。
    let project = project_service
        .create(
            CreateProjectInput {
                project_name: "合成夹具：外墙板施工记录".to_owned(),
                creator_account_id: "acc-w8-03".to_owned(),
                platform_id: "plat-w8-03".to_owned(),
                description: Some("test_fixture 合成项目".to_owned()),
                content_type: Some("video".to_owned()),
                primary_goal: None,
                target_audience: None,
                planned_publish_at: None,
            },
            &trace,
        )
        .await
        .expect("create project");
    assert!(!project.id.is_empty());

    // 2. 选题。
    let topic = topic_service
        .create(
            CreateTopicInput {
                title: "真实施工过程记录选题".to_owned(),
                core_angle: Some("阶段化施工记录".to_owned()),
                target_audience: None,
                audience_need: None,
                content_value: None,
                differentiation: None,
                content_type: None,
                marketing_goal: None,
                priority: None,
            },
            &trace,
        )
        .await
        .expect("create topic");
    assert!(!topic.id.is_empty());

    // 3. 研究任务 → 资料 → 证据 → 报告，链路关联回读。
    let research_task = research_task_service
        .create(
            CreateResearchTaskInput {
                project_id: project.id.clone(),
                title: "外墙板选材研究".to_owned(),
                research_question: Some("不同板材施工工序差异".to_owned()),
                objective: None,
                scope: None,
            },
            &trace,
        )
        .await
        .expect("create research task");
    assert_eq!(research_task.project_id, project.id);

    let source = source_service
        .create(
            CreateResearchSourceInput {
                research_task_id: research_task.id.clone(),
                source_type: Some("web".to_owned()),
                title: "行业公开资料（合成夹具）".to_owned(),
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
    assert_eq!(source.research_task_id, research_task.id);

    let evidence = evidence_service
        .create(
            CreateResearchEvidenceInput {
                research_source_id: source.id.clone(),
                evidence_grade: "B".to_owned(),
                methodology: None,
                sample_description: None,
                applicable_scope: None,
                limitations: None,
                verification_status: None,
            },
            &trace,
        )
        .await
        .expect("create research evidence");
    assert_eq!(evidence.research_source_id, source.id);

    let report = report_service
        .create(
            CreateResearchReportInput {
                research_task_id: research_task.id.clone(),
                title: "选材研究报告（合成夹具）".to_owned(),
                content: "合成夹具报告正文".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create research report");
    assert_eq!(report.research_task_id, research_task.id);

    // 4. 素材导入：本地临时目录夹具文件，启动导入并执行完成。
    let root_id = {
        let now = shared::time::current_timestamp_iso();
        sqlx::query(
            "INSERT INTO storage_roots (id, storage_name, storage_type, root_path, priority, status, is_default, created_at, updated_at)
             VALUES (?, ?, ?, ?, 1, 'online', 1, ?, ?)",
        )
        .bind("root-w8-03")
        .bind("本地磁盘（合成夹具）")
        .bind("local")
        .bind(root_dir.to_string_lossy().as_ref())
        .bind(&now)
        .bind(&now)
        .execute(&pool)
        .await
        .expect("seed storage root");
        "root-w8-03".to_owned()
    };
    let source_file = src_dir.join("clip-w8-03.mp4");
    std::fs::write(&source_file, b"creator-os-w8-03-fixture-bytes").expect("write source fixture");
    let source_path = source_file.to_string_lossy().into_owned();

    let job = import_service
        .start_import(&root_id, &source_path, None, &trace)
        .await
        .expect("start import");
    let done = import_service
        .execute_import(&job.id, &trace)
        .await
        .expect("execute import");
    let asset_id = done.asset_id.expect("imported asset id");
    let asset = asset_repo
        .find_by_id(&asset_id)
        .await
        .expect("read imported asset")
        .expect("imported asset record exists");
    assert!(!asset.id.is_empty());

    // 5. 文案版本。
    let script = script_service
        .create(
            CreateScriptInput {
                project_id: project.id.clone(),
                title: "首版文案（合成夹具）".to_owned(),
                opening: String::new(),
                body: String::new(),
                ending: String::new(),
                call_to_action: String::new(),
                publish_caption: String::new(),
                hashtags: Vec::new(),
                change_summary: None,
                version_source: ScriptVersionSource::Manual,
            },
            &trace,
        )
        .await
        .expect("create script");
    let script_version_id = script
        .current_version_id
        .clone()
        .expect("script current version id");
    assert_eq!(script.project_id, project.id);

    // 6. 分镜版本（绑定真实文案版本）。
    let storyboard = storyboard_service
        .create(
            CreateStoryboardInput {
                project_id: project.id.clone(),
                script_version_id,
                created_by: None,
                shots: vec![application::ShotDraft {
                    shot_number: 1,
                    duration_ms: Some(3_000),
                    shot_size: None,
                    camera_movement: None,
                    visual_description: "开场镜头（合成夹具）".to_owned(),
                    voiceover: None,
                    subtitle: None,
                    audio_notes: None,
                    location: None,
                    production_notes: None,
                    assets: Vec::new(),
                }],
            },
            &trace,
        )
        .await
        .expect("create storyboard version");
    assert_eq!(storyboard.project_id, project.id);
    assert_eq!(
        storyboard.script_version_id,
        script.current_version_id.as_deref().unwrap()
    );

    // 7. 制作记录。
    let production = production_service
        .create(
            CreateProductionInput {
                project_id: project.id.clone(),
                production_type: "shooting".to_owned(),
                production_status: None,
                shooting_date: None,
                location: None,
                needs_retake: None,
                duration_ms: None,
                cost_minor: None,
                currency_code: None,
                notes: None,
                started_at: None,
                completed_at: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create production record");
    assert_eq!(production.project_id, project.id);

    drop(pool);
    cleanup_db(&db_path);
    std::fs::remove_dir_all(&root_dir).ok();
    std::fs::remove_dir_all(&src_dir).ok();
}
