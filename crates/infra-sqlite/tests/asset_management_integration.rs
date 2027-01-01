//! W2-06 素材管理集成测试（真实临时 SQLite 库 + 迁移 + 仓储 + 应用服务）。
//!
//! 覆盖任务卡 §5：标签字典增删改查、归档 / 软删除、删除前引用检查（项目 / 镜头）、
//! 无引用素材删除、物理位置重新定位与可用性联动。探测端口由测试桩提供。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use application::AssetService;
use domain::asset::{
    Asset, AssetLocation, AssetMediaType, AssetRepository, AssetStorageStatus,
    LocationAvailability, StorageProbePort, StorageProbeResult, StorageRoot, StorageRootStatus,
    StorageType, TagStatus,
};
use infra_sqlite::asset::{
    SqliteAssetRepository, SqliteAssetTagRepository, SqliteStorageRootRepository,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

struct StubProbe {
    reachable: Arc<AtomicBool>,
}

impl StorageProbePort for StubProbe {
    async fn test_root(&self, _root: &StorageRoot) -> Result<(), AppError> {
        if self.reachable.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(AppError::from_code(
                ErrorCode::STORAGE_OFFLINE,
                TraceId::generate(),
            ))
        }
    }

    async fn probe_location(
        &self,
        _root: &StorageRoot,
        relative_path: &str,
    ) -> Result<StorageProbeResult, AppError> {
        if self.reachable.load(Ordering::SeqCst) && relative_path == "clip.mp4" {
            Ok(StorageProbeResult {
                exists: true,
                sha256: Some("b".repeat(64)),
                error: None,
            })
        } else {
            Ok(StorageProbeResult {
                exists: false,
                sha256: None,
                error: Some("STORAGE_OFFLINE".to_owned()),
            })
        }
    }
}

type Service = AssetService<
    SqliteAssetRepository,
    SqliteStorageRootRepository,
    SqliteAssetTagRepository,
    StubProbe,
    SqliteAuditRepository,
>;

fn temp_db_path() -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-06-{}.db", Uuid::new_v4()));
    path
}

async fn setup() -> (SqlitePool, Service, Arc<AtomicBool>) {
    let path = temp_db_path();
    let pool = connect(&path)
        .await
        .expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations");
    let reachable = Arc::new(AtomicBool::new(true));
    let service = AssetService::new(
        SqliteAssetRepository::new(pool.clone()),
        SqliteStorageRootRepository::new(pool.clone()),
        SqliteAssetTagRepository::new(pool.clone()),
        StubProbe {
            reachable: reachable.clone(),
        },
        SqliteAuditRepository::new(pool.clone()),
    );
    (pool, service, reachable)
}

fn trace() -> TraceId {
    TraceId::generate()
}

async fn seed_asset(pool: &SqlitePool) -> Asset {
    let now = current_timestamp_iso();
    let asset = Asset {
        id: new_uuid(),
        file_name: "clip.mp4".to_owned(),
        original_file_name: "原始片段.mp4".to_owned(),
        file_extension: Some("mp4".to_owned()),
        mime_type: Some("video/mp4".to_owned()),
        file_size: 1024,
        sha256: Some("b".repeat(64)),
        media_type: AssetMediaType::Video,
        duration_ms: Some(12000),
        width: Some(1920),
        height: Some(1080),
        storage_status: AssetStorageStatus::Offline,
        archived_at: None,
        created_at: now.clone(),
        updated_at: now,
    };
    SqliteAssetRepository::new(pool.clone())
        .create(&asset)
        .await
        .expect("create asset");
    asset
}

async fn seed_location(
    pool: &SqlitePool,
    asset_id: &str,
    root_id: &str,
    path: &str,
) -> AssetLocation {
    let now = current_timestamp_iso();
    let location = AssetLocation {
        id: new_uuid(),
        asset_id: asset_id.to_owned(),
        storage_root_id: root_id.to_owned(),
        relative_path: path.to_owned(),
        availability_status: LocationAvailability::Unavailable,
        last_checked_at: None,
        created_at: now.clone(),
    };
    SqliteAssetRepository::new(pool.clone())
        .create_location(&location)
        .await
        .expect("create location");
    location
}

async fn seed_project_chain(pool: &SqlitePool) {
    let now = current_timestamp_iso();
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
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind("proj-1")
    .bind("code-1")
    .bind("测试项目")
    .bind("acc-1")
    .bind("plat-1")
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .expect("seed project");
}

async fn link_project_asset(pool: &SqlitePool, asset_id: &str) {
    let now = current_timestamp_iso();
    sqlx::query(
        "INSERT INTO project_assets (id, project_id, asset_id, usage_type, created_at)
         VALUES (?, ?, ?, 'reference', ?)",
    )
    .bind(new_uuid())
    .bind("proj-1")
    .bind(asset_id)
    .bind(&now)
    .execute(pool)
    .await
    .expect("seed project asset link");
}

async fn link_shot_asset(pool: &SqlitePool, asset_id: &str) {
    let now = current_timestamp_iso();
    sqlx::query(
        "INSERT INTO scripts (id, project_id, title, script_status, revision, created_at, updated_at)
         VALUES (?, ?, ?, 'draft', 1, ?, ?)",
    )
    .bind("script-1")
    .bind("proj-1")
    .bind("测试文案")
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .expect("seed script");
    sqlx::query(
        "INSERT INTO script_versions (id, script_id, version_number, title, version_source, created_at)
         VALUES (?, ?, 1, ?, 'manual', ?)",
    )
    .bind("sv-1")
    .bind("script-1")
    .bind("测试文案")
    .bind(&now)
    .execute(pool)
    .await
    .expect("seed script version");
    sqlx::query(
        "INSERT INTO storyboard_versions (id, project_id, script_version_id, version_number, storyboard_status, created_at)
         VALUES (?, ?, ?, 1, 'draft', ?)",
    )
    .bind("sb-1")
    .bind("proj-1")
    .bind("sv-1")
    .bind(&now)
    .execute(pool)
    .await
    .expect("seed storyboard version");
    sqlx::query(
        "INSERT INTO storyboard_shots (id, storyboard_version_id, shot_number, visual_description)
         VALUES (?, ?, 1, '镜头')",
    )
    .bind("shot-1")
    .bind("sb-1")
    .execute(pool)
    .await
    .expect("seed shot");
    sqlx::query(
        "INSERT INTO shot_assets (id, shot_id, asset_id, usage_type, created_at)
         VALUES (?, ?, ?, 'reference', ?)",
    )
    .bind(new_uuid())
    .bind("shot-1")
    .bind(asset_id)
    .bind(&now)
    .execute(pool)
    .await
    .expect("seed shot asset link");
}

#[tokio::test]
async fn tag_crud_and_duplicate_code_conflict() {
    let (pool, service, _reachable) = setup().await;
    let trace = trace();

    let tag = service
        .create_tag(
            "产品截图".to_owned(),
            None,
            Some("素材".to_owned()),
            Some("产品图".to_owned()),
            &trace,
        )
        .await
        .expect("create tag");
    assert_eq!(tag.tag_code, "产品截图");

    let list = service.list_tags().await.expect("list tags");
    assert!(list.iter().any(|t| t.id == tag.id));

    let duplicate = service
        .create_tag(
            "另一名称".to_owned(),
            Some("产品截图".to_owned()),
            None,
            None,
            &trace,
        )
        .await;
    assert_eq!(
        duplicate.as_ref().unwrap_err().code,
        ErrorCode::CONFLICT.code
    );

    let updated = service
        .update_tag(
            &tag.id,
            Some("产品截图v2".to_owned()),
            Some("素材组".to_owned()),
            None,
            &trace,
        )
        .await
        .expect("update tag");
    assert_eq!(updated.tag_name, "产品截图v2");
    assert_eq!(updated.tag_category, Some("素材组".to_owned()));

    let archived = service
        .archive_tag(&tag.id, &trace)
        .await
        .expect("archive tag");
    assert_eq!(archived.status, TagStatus::Archived);

    drop(pool);
}

#[tokio::test]
async fn project_reference_blocks_delete() {
    let (pool, service, _reachable) = setup().await;
    let trace = trace();

    let asset = seed_asset(&pool).await;
    seed_project_chain(&pool).await;
    link_project_asset(&pool, &asset.id).await;

    let references = service
        .asset_references(&asset.id, &trace)
        .await
        .expect("reference summary");
    assert_eq!(references.project_count, 1);
    assert_eq!(references.shot_count, 0);
    assert!(references.has_reference());

    let err = service.delete_asset(&asset.id, &trace).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::CONFLICT.code);

    let kept = service
        .get_asset(&asset.id, &trace)
        .await
        .expect("asset retained");
    assert_eq!(kept.0.id, asset.id);

    drop(pool);
}

#[tokio::test]
async fn shot_reference_blocks_delete() {
    let (pool, service, _reachable) = setup().await;
    let trace = trace();

    let asset = seed_asset(&pool).await;
    seed_project_chain(&pool).await;
    link_shot_asset(&pool, &asset.id).await;

    let references = service
        .asset_references(&asset.id, &trace)
        .await
        .expect("reference summary");
    assert_eq!(references.project_count, 0);
    assert_eq!(references.shot_count, 1);

    let err = service.delete_asset(&asset.id, &trace).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::CONFLICT.code);

    drop(pool);
}

#[tokio::test]
async fn unreferenced_asset_record_removed() {
    let (pool, service, _reachable) = setup().await;
    let trace = trace();

    let asset = seed_asset(&pool).await;
    let root = service
        .create_storage_root(
            "本地磁盘".to_owned(),
            StorageType::Local,
            "/tmp/creator-os-test-root".to_owned(),
            1,
            true,
            None,
            &trace,
        )
        .await
        .expect("create root");
    seed_location(&pool, &asset.id, &root.id, "clip.mp4").await;

    let references = service
        .asset_references(&asset.id, &trace)
        .await
        .expect("reference summary");
    assert!(!references.has_reference());

    service
        .delete_asset(&asset.id, &trace)
        .await
        .expect("delete unreferenced asset");

    let gone = SqliteAssetRepository::new(pool.clone())
        .find_by_id(&asset.id)
        .await
        .expect("query after delete");
    assert!(gone.is_none());
    let locations = SqliteAssetRepository::new(pool.clone())
        .list_locations(&asset.id)
        .await
        .expect("locations after delete");
    assert!(locations.is_empty());

    drop(pool);
}

#[tokio::test]
async fn relocate_updates_path_and_reprobes() {
    let (pool, service, reachable) = setup().await;
    let trace = trace();

    let root = service
        .create_storage_root(
            "本地磁盘".to_owned(),
            StorageType::Local,
            "/tmp/creator-os-test-root".to_owned(),
            1,
            true,
            None,
            &trace,
        )
        .await
        .expect("create root");
    service
        .test_storage_root(&root.id, &trace)
        .await
        .expect("root online");

    let asset = seed_asset(&pool).await;
    let location = seed_location(&pool, &asset.id, &root.id, "clip.mp4").await;
    let verified = service
        .verify_asset_location(&location.id, &trace)
        .await
        .expect("verify online");
    assert_eq!(
        verified.availability_status,
        LocationAvailability::Available
    );

    let relocated = service
        .relocate_location(&location.id, None, "relocated.mp4".to_owned(), &trace)
        .await
        .expect("relocate to missing path");
    assert_eq!(relocated.relative_path, "relocated.mp4");
    assert_eq!(
        relocated.availability_status,
        LocationAvailability::Unavailable
    );
    let offline = service
        .get_asset(&asset.id, &trace)
        .await
        .expect("asset offline");
    assert_eq!(offline.0.storage_status, AssetStorageStatus::Offline);

    let back = service
        .relocate_location(&location.id, None, "clip.mp4".to_owned(), &trace)
        .await
        .expect("relocate back");
    assert_eq!(back.relative_path, "clip.mp4");
    assert_eq!(back.availability_status, LocationAvailability::Available);

    reachable.store(false, Ordering::SeqCst);
    let offline_root = service
        .test_storage_root(&root.id, &trace)
        .await
        .expect("root offline");
    assert_eq!(offline_root.status, StorageRootStatus::Offline);

    drop(pool);
}
