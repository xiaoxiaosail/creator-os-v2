//! W2-04 素材域集成测试（真实临时 SQLite 库 + 迁移 + 仓储 + 应用服务）。
//!
//! 覆盖：存储根 CRUD / 连接失败、素材位置与哈希去重、离线状态不丢记录。
//! 探测端口由测试桩提供（不在此 crate 引入 infra-storage 依赖）。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use application::{AssetService, ProjectAssetInput, RemoveProjectAssetInput};
use domain::asset::{
    Asset, AssetListQuery, AssetLocation, AssetMediaType, AssetRepository, AssetStorageStatus,
    LocationAvailability, StorageProbePort, StorageProbeResult, StorageRoot, StorageRootStatus,
    StorageType,
};
use infra_sqlite::asset::{
    SqliteAssetRepository, SqliteAssetTagRepository, SqliteStorageRootRepository,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageRequest, ValidatedPage};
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
    path.push(format!("creator-os-w2-04-{}.db", Uuid::new_v4()));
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
    // 让临时文件路径在 cleanup 时仍可访问：借用路径字符串不持有，靠 pool 连接跟踪。
    let _ = path;
    (pool, service, reachable)
}

fn trace() -> TraceId {
    TraceId::generate()
}

fn page() -> ValidatedPage {
    PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    }
    .validated(&trace())
    .expect("valid page")
}

async fn seed_asset(pool: &SqlitePool, sha256: Option<&str>) -> Asset {
    let now = current_timestamp_iso();
    let asset = Asset {
        id: new_uuid(),
        file_name: "clip.mp4".to_owned(),
        original_file_name: "原始片段.mp4".to_owned(),
        file_extension: Some("mp4".to_owned()),
        mime_type: Some("video/mp4".to_owned()),
        file_size: 1024,
        sha256: sha256.map(str::to_owned),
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

#[tokio::test]
async fn storage_root_crud_and_connection_failure() {
    let (pool, service, reachable) = setup().await;
    let trace = trace();

    let created = service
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
        .expect("create local root");
    assert_eq!(created.status, StorageRootStatus::Offline);
    assert_eq!(created.storage_type, StorageType::Local);
    assert!(created.is_default);

    let updated = service
        .update_storage_root(
            &created.id,
            Some("主存储".to_owned()),
            Some(StorageType::Nas),
            Some("\\\\nas\\share\\assets".to_owned()),
            Some(5),
            None,
            None,
            &trace,
        )
        .await
        .expect("update root");
    assert_eq!(updated.storage_name, "主存储");
    assert_eq!(updated.storage_type, StorageType::Nas);
    assert_eq!(updated.priority, 5);

    let list = service
        .list_storage_roots(&page(), &trace)
        .await
        .expect("list roots");
    assert_eq!(list.total, 1);
    assert_eq!(list.items[0].id, created.id);

    // 连接成功 → online、last_error 清空
    let online = service
        .test_storage_root(&created.id, &trace)
        .await
        .expect("test ok");
    assert_eq!(online.status, StorageRootStatus::Online);
    assert!(online.last_error.is_none());
    assert!(online.last_checked_at.is_some());

    // 连接失败 → offline、last_error 写入、不删除记录
    reachable.store(false, Ordering::SeqCst);
    let offline = service
        .test_storage_root(&created.id, &trace)
        .await
        .expect("test fail");
    assert_eq!(offline.status, StorageRootStatus::Offline);
    assert_eq!(offline.last_error.as_deref(), Some("STORAGE_OFFLINE"));
    let still_there = service
        .list_storage_roots(&page(), &trace)
        .await
        .expect("list after failure");
    assert_eq!(still_there.total, 1);

    drop(pool);
}

#[tokio::test]
async fn asset_locations_and_hash_dedup() {
    let (pool, service, _reachable) = setup().await;
    let trace = trace();

    let root = service
        .create_storage_root(
            "本地".to_owned(),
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

    let digest = "b".repeat(64);
    let asset = seed_asset(&pool, None).await;
    let now = current_timestamp_iso();
    let location = AssetLocation {
        id: new_uuid(),
        asset_id: asset.id.clone(),
        storage_root_id: root.id.clone(),
        relative_path: "clip.mp4".to_owned(),
        availability_status: LocationAvailability::Unavailable,
        last_checked_at: None,
        created_at: now.clone(),
    };
    SqliteAssetRepository::new(pool.clone())
        .create_location(&location)
        .await
        .expect("create location");

    // 探测成功 → 真实哈希写入 assets.sha256 + asset_hashes，位置 available，资产 online。
    let verified = service
        .verify_asset_location(&location.id, &trace)
        .await
        .expect("verify location");
    assert_eq!(
        verified.availability_status,
        LocationAvailability::Available
    );
    let fetched = service
        .get_asset(&asset.id, &trace)
        .await
        .expect("get asset");
    assert_eq!(fetched.0.sha256.as_deref(), Some(digest.as_str()));
    assert_eq!(fetched.0.storage_status, AssetStorageStatus::Online);

    // 同 digest 的第二份逻辑资产也可写入 asset_hashes，按 digest 去重查询命中两条；
    // 同一资产同算法同 digest 重复写入不产生重复行（UNIQUE）。
    let second = seed_asset(&pool, Some(digest.as_str())).await;
    let repo = SqliteAssetRepository::new(pool.clone());
    repo.save_sha256_hash(&asset.id, &digest, None, &now)
        .await
        .expect("idempotent hash insert");
    let duplicates = service
        .find_by_sha256(&digest)
        .await
        .expect("find by sha256");
    assert_eq!(duplicates.len(), 2);
    assert!(duplicates.iter().any(|a| a.id == asset.id));
    assert!(duplicates.iter().any(|a| a.id == second.id));

    // 相对路径不得为绝对路径（CHECK / 端口校验）
    assert!(!domain::asset::is_safe_relative_path("/etc/passwd"));
    let list = service
        .list_assets(
            &AssetListQuery {
                media_type: Some(AssetMediaType::Video),
                storage_status: Some(AssetStorageStatus::Online),
                ..Default::default()
            },
            &page(),
            &trace,
        )
        .await
        .expect("list assets");
    assert_eq!(list.total, 1);
    let all = service
        .list_assets(&AssetListQuery::default(), &page(), &trace)
        .await
        .expect("list all assets");
    assert_eq!(all.total, 2);

    drop(pool);
}

#[tokio::test]
async fn offline_status_does_not_drop_records() {
    let (pool, service, reachable) = setup().await;
    let trace = trace();

    let root = service
        .create_storage_root(
            "NAS".to_owned(),
            StorageType::Nas,
            "\\\\nas\\share".to_owned(),
            1,
            true,
            None,
            &trace,
        )
        .await
        .expect("create root");
    let asset = seed_asset(&pool, None).await;
    let now = current_timestamp_iso();
    let location = AssetLocation {
        id: new_uuid(),
        asset_id: asset.id.clone(),
        storage_root_id: root.id.clone(),
        relative_path: "clip.mp4".to_owned(),
        availability_status: LocationAvailability::Available,
        last_checked_at: Some(now.clone()),
        created_at: now.clone(),
    };
    SqliteAssetRepository::new(pool.clone())
        .create_location(&location)
        .await
        .expect("create location");
    SqliteAssetRepository::new(pool.clone())
        .update_storage_status(&asset.id, AssetStorageStatus::Online)
        .await
        .expect("set online");

    // 存储根离线 → location 变 unavailable、asset 变 offline，记录全部保留。
    reachable.store(false, Ordering::SeqCst);
    let verified = service
        .verify_asset_location(&location.id, &trace)
        .await
        .expect("verify offline");
    assert_eq!(
        verified.availability_status,
        LocationAvailability::Unavailable
    );
    let (after, _) = service
        .get_asset(&asset.id, &trace)
        .await
        .expect("asset retained");
    assert_eq!(after.storage_status, AssetStorageStatus::Offline);
    let locations = service
        .list_asset_locations(&asset.id, &trace)
        .await
        .expect("locations retained");
    assert_eq!(locations.len(), 1);
    assert_eq!(
        locations[0].availability_status,
        LocationAvailability::Unavailable
    );

    // 标签整体替换与归档不删记录
    let tag_id = new_uuid();
    sqlx::query(
        "INSERT INTO tags (id, tag_code, tag_name, status, created_at, updated_at)
         VALUES (?, 'test_tag', '测试标签', 'active', ?, ?)",
    )
    .bind(&tag_id)
    .bind(&now)
    .bind(&now)
    .execute(&pool)
    .await
    .expect("seed tag");
    let (_, tags) = service
        .update_asset_tags(&asset.id, std::slice::from_ref(&tag_id), &trace)
        .await
        .expect("replace tags");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].id, tag_id);
    let archived = service
        .archive_asset(&asset.id, &trace)
        .await
        .expect("archive");
    assert!(archived.archived_at.is_some());
    assert_eq!(
        service
            .list_asset_locations(&asset.id, &trace)
            .await
            .expect("locations")
            .len(),
        1
    );

    drop(pool);
}

#[tokio::test]
async fn project_asset_link_add_remove_and_filter() {
    let (pool, service, _reachable) = setup().await;
    let trace = trace();

    sqlx::query(
        "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
         VALUES (?, ?, ?, 'video', 'active')",
    )
    .bind("plat-1")
    .bind("douyin")
    .bind("抖音")
    .execute(&pool)
    .await
    .expect("seed platform");
    sqlx::query(
        "INSERT INTO creator_accounts (id, name, platform_id, status) VALUES (?, ?, ?, 'active')",
    )
    .bind("acc-1")
    .bind("我的账号")
    .bind("plat-1")
    .execute(&pool)
    .await
    .expect("seed account");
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

    let asset = seed_asset(&pool, Some("sha-a")).await;

    let link = service
        .add_project_asset(
            ProjectAssetInput {
                project_id: "proj-1".to_owned(),
                asset_id: asset.id.clone(),
                usage_type: None,
                description: None,
            },
            &trace,
        )
        .await
        .expect("add asset to project");
    assert_eq!(link.project_id, "proj-1");
    assert_eq!(link.asset_id, asset.id);
    assert_eq!(link.usage_type, "reference");

    let filtered = service
        .list_assets(
            &AssetListQuery {
                keyword: None,
                media_type: None,
                storage_status: None,
                tag_id: None,
                project_id: Some("proj-1".to_owned()),
            },
            &page(),
            &trace,
        )
        .await
        .expect("list by project");
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].id, asset.id);

    service
        .remove_project_asset(
            RemoveProjectAssetInput {
                project_id: "proj-1".to_owned(),
                asset_id: asset.id.clone(),
            },
            &trace,
        )
        .await
        .expect("remove asset from project");

    let filtered_after = service
        .list_assets(
            &AssetListQuery {
                keyword: None,
                media_type: None,
                storage_status: None,
                tag_id: None,
                project_id: Some("proj-1".to_owned()),
            },
            &page(),
            &trace,
        )
        .await
        .expect("list by project after remove");
    assert_eq!(filtered_after.total, 0);

    let missing = service
        .remove_project_asset(
            RemoveProjectAssetInput {
                project_id: "proj-1".to_owned(),
                asset_id: asset.id.clone(),
            },
            &trace,
        )
        .await;
    assert!(missing.is_err());
    assert_eq!(
        missing.expect_err("second remove must fail").code,
        ErrorCode::NOT_FOUND.code
    );

    drop(pool);
}
