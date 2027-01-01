//! W2-05 素材导入任务链路集成测试（真实临时 SQLite 库 + 临时目录 + 真实文件适配器）。
//!
//! 覆盖：导入成功（复制 / 校验 / 建素材与位置）、重复哈希复用、失败可重试、取消与非法
//! 迁移拒绝、重启恢复残留任务、缩略图缺失降级不失败。

use std::path::PathBuf;

use application::ImportService;
use domain::asset::{
    AssetRepository, AssetStorageStatus, LocationAvailability, StorageRoot, StorageRootStatus,
    StorageType,
};
use domain::asset_import::{ImportJob, ImportJobRepository, ImportListQuery, ImportStatus};
use infra_sqlite::asset::{SqliteAssetRepository, SqliteStorageRootRepository};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::import_job::SqliteImportJobRepository;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::SqliteOutboxRepository;
use infra_storage::LocalFsAdapter;
use shared::error::ErrorCode;
use shared::id::new_uuid;
use shared::pagination::{PageRequest, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

type TestImportService = ImportService<
    SqliteImportJobRepository,
    SqliteAssetRepository,
    SqliteStorageRootRepository,
    LocalFsAdapter,
    SqliteOutboxRepository,
    SqliteAuditRepository,
>;

fn temp_path(label: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-05-{}-{}", label, Uuid::new_v4()));
    path
}

fn write_source(dir: &PathBuf, name: &str, content: &[u8]) -> String {
    std::fs::create_dir_all(dir).expect("create source dir");
    let path = dir.join(name);
    std::fs::write(&path, content).expect("write source file");
    path.to_string_lossy().into_owned()
}

async fn seed_root(pool: &SqlitePool, root_path: &str) -> StorageRoot {
    let id = new_uuid();
    let now = current_timestamp_iso();
    sqlx::query(
        "INSERT INTO storage_roots (id, storage_name, storage_type, root_path, priority, status, is_default, created_at, updated_at)
         VALUES (?, ?, ?, ?, 1, 'online', 1, ?, ?)",
    )
    .bind(&id)
    .bind("本地磁盘".to_owned())
    .bind("local")
    .bind(root_path)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .expect("seed storage root");
    StorageRoot {
        id,
        storage_name: "本地磁盘".to_owned(),
        storage_type: StorageType::Local,
        root_path: root_path.to_owned(),
        priority: 1,
        status: StorageRootStatus::Online,
        last_checked_at: Some(now.clone()),
        last_error: None,
        capabilities_json: None,
        is_default: true,
        created_at: now.clone(),
        updated_at: now,
    }
}

struct Fixture {
    pool: SqlitePool,
    svc: TestImportService,
    assets: SqliteAssetRepository,
    import_jobs: SqliteImportJobRepository,
    db_path: PathBuf,
    root_dir: PathBuf,
    src_dir: PathBuf,
}

async fn setup() -> Fixture {
    let db_path = temp_path("db");
    let pool = connect(&db_path)
        .await
        .expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations");
    let root_dir = temp_path("root");
    std::fs::create_dir_all(&root_dir).expect("create root dir");
    let src_dir = temp_path("src");
    let asset_repo = SqliteAssetRepository::new(pool.clone());
    let import_repo = SqliteImportJobRepository::new(pool.clone());
    let svc = ImportService::new(
        import_repo.clone(),
        asset_repo.clone(),
        SqliteStorageRootRepository::new(pool.clone()),
        LocalFsAdapter::new(),
        SqliteOutboxRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    );
    Fixture {
        pool,
        svc,
        assets: asset_repo,
        import_jobs: import_repo,
        db_path,
        root_dir,
        src_dir,
    }
}

impl Fixture {
    fn cleanup(self) {
        let Fixture {
            pool,
            db_path,
            root_dir,
            src_dir,
            ..
        } = self;
        drop(pool);
        for suffix in ["", "-wal", "-shm"] {
            let mut file = db_path.clone();
            file.set_extension(format!("db{suffix}"));
            let _ = std::fs::remove_file(file);
        }
        std::fs::remove_dir_all(&root_dir).ok();
        std::fs::remove_dir_all(&src_dir).ok();
    }
}

fn validated_page() -> ValidatedPage {
    let trace = TraceId::generate();
    PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    }
    .validated(&trace)
    .expect("valid page")
}

#[tokio::test]
async fn successful_import_creates_asset_location_and_record() {
    let fx = setup().await;
    let trace = TraceId::generate();
    let root = seed_root(&fx.pool, fx.root_dir.to_string_lossy().as_ref()).await;
    let source = write_source(&fx.src_dir, "clip.mp4", b"hello-creator-os-001");

    let job = fx
        .svc
        .start_import(&root.id, &source, None, &trace)
        .await
        .expect("start import");
    assert_eq!(job.status, ImportStatus::Pending);
    assert_eq!(job.progress, 0);
    assert!(job.sha256.is_some());

    let done = fx
        .svc
        .execute_import(&job.id, &trace)
        .await
        .expect("execute import");
    assert_eq!(done.status, ImportStatus::Completed);
    assert_eq!(done.progress, 100);
    let asset_id = done.asset_id.clone().expect("asset id");

    let asset = fx
        .assets
        .find_by_id(&asset_id)
        .await
        .expect("query asset")
        .expect("asset exists");
    assert_eq!(asset.sha256, done.sha256);
    assert_eq!(asset.storage_status, AssetStorageStatus::Online);

    let locations = fx
        .assets
        .list_locations(&asset_id)
        .await
        .expect("list locations");
    assert_eq!(locations.len(), 1);
    assert_eq!(
        locations[0].availability_status,
        LocationAvailability::Available
    );
    assert!(fx.root_dir.join(&locations[0].relative_path).exists());

    let events = sqlx::query("SELECT event_type FROM outbox_events WHERE aggregate_id = ?")
        .bind(&job.id)
        .fetch_all(&fx.pool)
        .await
        .expect("query outbox events");
    assert!(!events.is_empty());

    fx.cleanup();
}

#[tokio::test]
async fn duplicate_hash_reuses_existing_asset() {
    let fx = setup().await;
    let trace = TraceId::generate();
    let root = seed_root(&fx.pool, fx.root_dir.to_string_lossy().as_ref()).await;
    let source = write_source(&fx.src_dir, "clip.mp4", b"hello-creator-os-002");

    let first = fx
        .svc
        .start_import(&root.id, &source, None, &trace)
        .await
        .expect("first start");
    let first_done = fx
        .svc
        .execute_import(&first.id, &trace)
        .await
        .expect("first execute");

    let second = fx
        .svc
        .start_import(&root.id, &source, None, &trace)
        .await
        .expect("second start");
    assert_eq!(second.status, ImportStatus::Completed);
    assert_eq!(second.progress, 100);
    assert_eq!(second.asset_id, first_done.asset_id);

    let locations = fx
        .assets
        .list_locations(first_done.asset_id.as_ref().expect("asset"))
        .await
        .expect("locations");
    assert_eq!(locations.len(), 1);

    fx.cleanup();
}

#[tokio::test]
async fn failed_import_can_be_retried_and_succeeds() {
    let fx = setup().await;
    let trace = TraceId::generate();
    let root = seed_root(&fx.pool, fx.root_dir.to_string_lossy().as_ref()).await;
    let source = write_source(&fx.src_dir, "broken.mp4", b"retry-me-content");

    let job = fx
        .svc
        .start_import(&root.id, &source, None, &trace)
        .await
        .expect("start");

    // 删除源文件：复制阶段失败，任务进入 failed。
    std::fs::remove_file(&source).expect("remove source");
    let failed = fx.svc.execute_import(&job.id, &trace).await;
    assert!(failed.is_err());
    let failed_job = fx
        .svc
        .get_import(&job.id, &trace)
        .await
        .expect("load failed job");
    assert_eq!(failed_job.status, ImportStatus::Failed);
    assert!(failed_job.error_code.is_some());

    // 恢复源文件后重试：失败任务回到排队态并重新执行成功。
    let _ = write_source(&fx.src_dir, "broken.mp4", b"retry-me-content");
    let retried = fx.svc.retry_import(&job.id, &trace).await.expect("retry");
    assert_eq!(retried.status, ImportStatus::Completed);
    assert_eq!(retried.progress, 100);
    assert!(retried.asset_id.is_some());

    fx.cleanup();
}

#[tokio::test]
async fn cancel_rejects_execution_and_illegal_transitions() {
    let fx = setup().await;
    let trace = TraceId::generate();
    let root = seed_root(&fx.pool, fx.root_dir.to_string_lossy().as_ref()).await;
    let source = write_source(&fx.src_dir, "cancel.mp4", b"cancel-me");

    let job = fx
        .svc
        .start_import(&root.id, &source, None, &trace)
        .await
        .expect("start");
    let cancelled = fx.svc.cancel_import(&job.id, &trace).await.expect("cancel");
    assert_eq!(cancelled.status, ImportStatus::Cancelled);

    // 终态不可再次执行。
    let again = fx.svc.execute_import(&job.id, &trace).await;
    assert!(again.is_err());
    assert_eq!(
        again.expect_err("illegal transition").code,
        ErrorCode::WORKFLOW_STATE_INVALID.code
    );

    fx.cleanup();
}

#[tokio::test]
async fn recover_interrupted_resets_active_jobs_to_pending() {
    let fx = setup().await;
    let trace = TraceId::generate();
    let root = seed_root(&fx.pool, fx.root_dir.to_string_lossy().as_ref()).await;
    let now = current_timestamp_iso();

    let stuck_copying = ImportJob {
        id: new_uuid(),
        source_path: "/tmp/stuck-copying.mp4".to_owned(),
        target_storage_id: root.id.clone(),
        asset_id: None,
        status: ImportStatus::Copying,
        progress: 20,
        original_file_name: "stuck-copying.mp4".to_owned(),
        file_name: Some("stuck-copying.mp4".to_owned()),
        file_extension: Some("mp4".to_owned()),
        mime_type: None,
        file_size: Some(10),
        sha256: None,
        media_type: Some(domain::asset::AssetMediaType::Video),
        thumbnail_relative_path: None,
        thumbnail_status: None,
        error_message: None,
        error_code: None,
        attempt_count: 1,
        created_at: now.clone(),
        completed_at: None,
        updated_at: now.clone(),
    };
    let mut stuck_verifying = stuck_copying.clone();
    stuck_verifying.id = new_uuid();
    stuck_verifying.status = ImportStatus::Verifying;
    stuck_verifying.progress = 60;
    stuck_verifying.original_file_name = "stuck-verifying.mp4".to_owned();
    stuck_verifying.file_name = Some("stuck-verifying.mp4".to_owned());

    let mut queued = stuck_copying.clone();
    queued.id = new_uuid();
    queued.status = ImportStatus::Pending;
    queued.progress = 0;
    queued.original_file_name = "queued.mp4".to_owned();
    queued.file_name = Some("queued.mp4".to_owned());

    fx.import_jobs
        .create(&stuck_copying)
        .await
        .expect("seed copying");
    fx.import_jobs
        .create(&stuck_verifying)
        .await
        .expect("seed verifying");
    fx.import_jobs.create(&queued).await.expect("seed pending");

    let recovered = fx.svc.recover_interrupted(&trace).await.expect("recover");
    assert!(recovered.contains(&stuck_copying.id));
    assert!(recovered.contains(&stuck_verifying.id));
    assert!(!recovered.contains(&queued.id));

    let back = fx
        .svc
        .get_import(&stuck_copying.id, &trace)
        .await
        .expect("load");
    assert_eq!(back.status, ImportStatus::Pending);
    assert_eq!(back.progress, 0);
    let back = fx
        .svc
        .get_import(&stuck_verifying.id, &trace)
        .await
        .expect("load");
    assert_eq!(back.status, ImportStatus::Pending);
    let still_queued = fx.svc.get_import(&queued.id, &trace).await.expect("load");
    assert_eq!(still_queued.status, ImportStatus::Pending);

    let list = fx
        .svc
        .list_imports(&ImportListQuery::default(), &validated_page())
        .await
        .expect("list");
    assert_eq!(list.total, 3);

    fx.cleanup();
}

#[tokio::test]
async fn thumbnail_missing_degrades_without_failing_import() {
    let fx = setup().await;
    let trace = TraceId::generate();
    let root = seed_root(&fx.pool, fx.root_dir.to_string_lossy().as_ref()).await;
    // 文本文件：适配器不生成缩略图，降级为 unavailable，不阻断完成。
    let source = write_source(&fx.src_dir, "notes.txt", b"plain notes body");

    let job = fx
        .svc
        .start_import(&root.id, &source, None, &trace)
        .await
        .expect("start");
    let done = fx
        .svc
        .execute_import(&job.id, &trace)
        .await
        .expect("execute");
    assert_eq!(done.status, ImportStatus::Completed);
    assert_eq!(done.thumbnail_status, Some("unavailable".to_owned()));
    assert!(done.thumbnail_relative_path.is_none());

    fx.cleanup();
}
