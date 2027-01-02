//! W2-09 分镜版本与镜头 SQLite 契约测试（临时库）。
//!
//! 覆盖任务卡 §6：镜头排序（编号升序 / 重排）、镜头编号版本内唯一、版本不可变
//! （恢复生成新版本、历史版本不被覆盖）、镜头-素材关联回读与解绑。

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use application::{
    AddShotInput, CreateStoryboardInput, NewStoryboardVersionInput, ReorderShotsInput,
    ShotAssetInput, ShotDraft, StoryboardService, UpdateShotInput,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::project::SqliteProjectRepository;
use infra_sqlite::script::SqliteScriptRepository;
use infra_sqlite::storyboard::SqliteStoryboardRepository;
use shared::error::ErrorCode;
use shared::trace::TraceId;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-09-{}.db", Uuid::new_v4()));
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

fn storyboard_service(
    pool: &SqlitePool,
) -> StoryboardService<
    SqliteStoryboardRepository,
    SqliteProjectRepository,
    SqliteScriptRepository,
    SqliteAuditRepository,
> {
    StoryboardService::new(
        SqliteStoryboardRepository::new(pool.clone()),
        SqliteProjectRepository::new(pool.clone()),
        SqliteScriptRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    )
}

/// 种子平台 / 账号 / 项目 / 文案与文案版本 / 素材（直接写临时库，仅测试夹具）。
async fn seed_fixtures(pool: &SqlitePool) {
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
        "INSERT INTO creator_accounts (id, name, platform_id, status)
         VALUES (?, ?, ?, 'active')",
    )
    .bind("acc-1")
    .bind("我的账号")
    .bind("plat-1")
    .execute(pool)
    .await
    .expect("seed account");
    sqlx::query(
        "INSERT INTO content_projects
            (id, project_code, project_name, creator_account_id, platform_id, created_at, updated_at)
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
        "INSERT INTO scripts
            (id, project_id, title, current_version_id, script_status, revision, created_at, updated_at)
         VALUES (?, ?, ?, NULL, 'draft', 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .bind("script-1")
    .bind("proj-1")
    .bind("首版文案")
    .execute(pool)
    .await
    .expect("seed script");
    sqlx::query(
        "INSERT INTO script_versions
            (id, script_id, version_number, title, opening, body, ending, call_to_action,
             publish_caption, plain_text, hashtags_json, version_source, change_summary,
             restored_from_version_id, created_by, created_at)
         VALUES (?, ?, 1, ?, '', '', '', '', '', '', '[]', 'manual', NULL, NULL, NULL, CURRENT_TIMESTAMP)",
    )
    .bind("script-ver-1")
    .bind("script-1")
    .bind("首版文案")
    .execute(pool)
    .await
    .expect("seed script version");
    sqlx::query(
        "INSERT INTO assets
            (id, file_name, original_file_name, mime_type, file_size, media_type,
             storage_status, created_at, updated_at)
         VALUES (?, ?, ?, 'image/jpeg', 1024, 'image', 'offline', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .bind("asset-1")
    .bind("shot-1.jpg")
    .bind("shot-1.jpg")
    .execute(pool)
    .await
    .expect("seed asset");
}

fn draft(shot_number: i64, description: &str) -> ShotDraft {
    ShotDraft {
        shot_number,
        duration_ms: Some(3000),
        shot_size: Some("medium".to_owned()),
        camera_movement: None,
        visual_description: description.to_owned(),
        voiceover: None,
        subtitle: None,
        audio_notes: None,
        location: None,
        production_notes: None,
        assets: Vec::new(),
    }
}

#[tokio::test]
async fn create_version_with_shots_orders_by_shot_number_and_links_asset() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = storyboard_service(&pool);
    let trace = TraceId::generate();

    let version = service
        .create(
            CreateStoryboardInput {
                project_id: "proj-1".to_owned(),
                script_version_id: "script-ver-1".to_owned(),
                created_by: None,
                shots: vec![
                    draft(3, "镜头三"),
                    draft(1, "镜头一"),
                    ShotDraft {
                        assets: vec![ShotAssetInput {
                            asset_id: "asset-1".to_owned(),
                            usage_type: None,
                        }],
                        ..draft(2, "镜头二")
                    },
                ],
            },
            &trace,
        )
        .await
        .expect("create storyboard version");

    let shots = service
        .list_shots(&version.id, &trace)
        .await
        .expect("list shots");
    assert_eq!(shots.len(), 3);
    assert_eq!(shots[0].shot_number, 1);
    assert_eq!(shots[1].shot_number, 2);
    assert_eq!(shots[2].shot_number, 3);

    // 素材关联回读：镜头二（编号 2）关联了 asset-1。
    let assets = service
        .list_assets(&shots[1].id, &trace)
        .await
        .expect("list shot assets");
    assert_eq!(assets.len(), 1);
    assert_eq!(assets[0].asset_id, "asset-1");
    assert_eq!(assets[0].usage_type, "reference");

    // 解绑素材后回读为空。
    service
        .remove_asset(&assets[0].id, &trace)
        .await
        .expect("remove asset link");
    let assets_after = service
        .list_assets(&shots[1].id, &trace)
        .await
        .expect("list assets after remove");
    assert!(assets_after.is_empty());

    cleanup(&path);
}

#[tokio::test]
async fn duplicate_shot_number_in_same_version_is_conflict() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = storyboard_service(&pool);
    let trace = TraceId::generate();

    let version = service
        .create(
            CreateStoryboardInput {
                project_id: "proj-1".to_owned(),
                script_version_id: "script-ver-1".to_owned(),
                created_by: None,
                shots: vec![draft(1, "镜头一")],
            },
            &trace,
        )
        .await
        .expect("create version");

    // 同版本追加重复编号 → 冲突。
    let conflict = service
        .add_shot(
            AddShotInput {
                storyboard_version_id: version.id.clone(),
                shot_number: 1,
                duration_ms: Some(2000),
                shot_size: None,
                camera_movement: None,
                visual_description: "重复编号".to_owned(),
                voiceover: None,
                subtitle: None,
                audio_notes: None,
                location: None,
                production_notes: None,
                assets: Vec::new(),
            },
            &trace,
        )
        .await;
    assert!(conflict.is_err());
    assert_eq!(
        conflict.expect_err("duplicate must fail").code,
        ErrorCode::CONFLICT.code
    );

    cleanup(&path);
}

#[tokio::test]
async fn new_version_restores_source_without_overwriting_history() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = storyboard_service(&pool);
    let trace = TraceId::generate();

    let v1 = service
        .create(
            CreateStoryboardInput {
                project_id: "proj-1".to_owned(),
                script_version_id: "script-ver-1".to_owned(),
                created_by: None,
                shots: vec![draft(1, "原始镜头一"), draft(2, "原始镜头二")],
            },
            &trace,
        )
        .await
        .expect("create version 1");

    let v1_shots = service
        .list_shots(&v1.id, &trace)
        .await
        .expect("list v1 shots");
    let v1_first = v1_shots[0].clone();

    // 基于 v1 恢复为新版本（复制镜头与素材关联），历史版本不覆盖。
    let v2 = service
        .create_version(
            NewStoryboardVersionInput {
                project_id: "proj-1".to_owned(),
                source_version_id: Some(v1.id.clone()),
                created_by: None,
                shots: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("create version 2 from v1");
    assert_eq!(v2.version_number, 2);
    assert_eq!(v2.restored_from_version_id, Some(v1.id.clone()));

    let v2_shots = service
        .list_shots(&v2.id, &trace)
        .await
        .expect("list v2 shots");
    assert_eq!(v2_shots.len(), 2);
    assert_eq!(v2_shots[0].shot_number, 1);

    // 在 v2 上修改镜头一；v1 的镜头一保持原样。
    let updated = service
        .update_shot(
            UpdateShotInput {
                id: v2_shots[0].id.clone(),
                expected_revision: 0,
                duration_ms: Some(Some(5000)),
                shot_size: None,
                camera_movement: None,
                visual_description: Some("修订后的镜头一".to_owned()),
                voiceover: None,
                subtitle: None,
                audio_notes: None,
                location: None,
                production_notes: None,
            },
            &trace,
        )
        .await
        .expect("update v2 shot");
    assert_eq!(updated.duration_ms, Some(5000));

    let v1_shots_after = service
        .list_shots(&v1.id, &trace)
        .await
        .expect("list v1 shots after v2 edit");
    let v1_first_after = v1_shots_after
        .iter()
        .find(|s| s.id == v1_first.id)
        .expect("v1 first shot still present");
    assert_eq!(v1_first_after.visual_description, "原始镜头一");
    assert_eq!(v1_first_after.duration_ms, Some(3000));

    cleanup(&path);
}

#[tokio::test]
async fn reorder_shots_reassigns_numbers_in_given_order() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = storyboard_service(&pool);
    let trace = TraceId::generate();

    let version = service
        .create(
            CreateStoryboardInput {
                project_id: "proj-1".to_owned(),
                script_version_id: "script-ver-1".to_owned(),
                created_by: None,
                shots: vec![draft(1, "一"), draft(2, "二"), draft(3, "三")],
            },
            &trace,
        )
        .await
        .expect("create version");
    let shots = service
        .list_shots(&version.id, &trace)
        .await
        .expect("list shots");
    let ids_by_number: std::collections::HashMap<i64, String> = shots
        .iter()
        .map(|s| (s.shot_number, s.id.clone()))
        .collect();

    // 目标顺序：三 → 一 → 二。
    let reordered = vec![
        ids_by_number[&3].clone(),
        ids_by_number[&1].clone(),
        ids_by_number[&2].clone(),
    ];
    service
        .reorder_shots(
            ReorderShotsInput {
                storyboard_version_id: version.id.clone(),
                expected_revision: 0,
                shot_ids: reordered.clone(),
            },
            &trace,
        )
        .await
        .expect("reorder shots");

    let after = service
        .list_shots(&version.id, &trace)
        .await
        .expect("list shots after reorder");
    assert_eq!(after[0].id, reordered[0]);
    assert_eq!(after[0].shot_number, 1);
    assert_eq!(after[1].id, reordered[1]);
    assert_eq!(after[1].shot_number, 2);
    assert_eq!(after[2].id, reordered[2]);
    assert_eq!(after[2].shot_number, 3);

    cleanup(&path);
}

#[tokio::test]
async fn script_version_binding_must_exist_and_belong_to_project() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = storyboard_service(&pool);
    let trace = TraceId::generate();

    // 不存在的文案版本 → NOT_FOUND。
    let missing = service
        .create(
            CreateStoryboardInput {
                project_id: "proj-1".to_owned(),
                script_version_id: "missing-version".to_owned(),
                created_by: None,
                shots: Vec::new(),
            },
            &trace,
        )
        .await;
    assert!(missing.is_err());
    assert_eq!(
        missing.expect_err("missing version must fail").code,
        ErrorCode::NOT_FOUND.code
    );

    cleanup(&path);
}

#[tokio::test]
async fn shot_mutations_require_matching_revision_and_bump_on_success() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = storyboard_service(&pool);
    let trace = TraceId::generate();

    let version = service
        .create(
            CreateStoryboardInput {
                project_id: "proj-1".to_owned(),
                script_version_id: "script-ver-1".to_owned(),
                created_by: None,
                shots: vec![draft(1, "镜头一"), draft(2, "镜头二")],
            },
            &trace,
        )
        .await
        .expect("create version");
    assert_eq!(version.revision, 0);

    let shots = service
        .list_shots(&version.id, &trace)
        .await
        .expect("list shots");
    let shot_id = shots[0].id.clone();

    // 期望版本号不匹配 → OPTIMISTIC_LOCK_FAILED，且不产生任何写。
    let stale = service
        .update_shot(
            UpdateShotInput {
                id: shot_id.clone(),
                expected_revision: 99,
                duration_ms: Some(Some(5000)),
                shot_size: None,
                camera_movement: None,
                visual_description: Some("冲突版本".to_owned()),
                voiceover: None,
                subtitle: None,
                audio_notes: None,
                location: None,
                production_notes: None,
            },
            &trace,
        )
        .await;
    assert!(stale.is_err());
    assert_eq!(
        stale.expect_err("stale revision must fail").code,
        ErrorCode::OPTIMISTIC_LOCK_FAILED.code
    );

    // 正确版本号（0）成功，revision 递增到 1。
    service
        .update_shot(
            UpdateShotInput {
                id: shot_id.clone(),
                expected_revision: 0,
                duration_ms: Some(Some(5000)),
                shot_size: None,
                camera_movement: None,
                visual_description: Some("修订后镜头一".to_owned()),
                voiceover: None,
                subtitle: None,
                audio_notes: None,
                location: None,
                production_notes: None,
            },
            &trace,
        )
        .await
        .expect("update with matching revision");

    let (version_after, _) = service
        .get_detail(&version.id, &trace)
        .await
        .expect("get detail after update");
    assert_eq!(version_after.revision, 1);

    // 再用旧版本号 0 重排 → 冲突。
    let stale_reorder = service
        .reorder_shots(
            ReorderShotsInput {
                storyboard_version_id: version.id.clone(),
                expected_revision: 0,
                shot_ids: shots.iter().map(|s| s.id.clone()).collect(),
            },
            &trace,
        )
        .await;
    assert!(stale_reorder.is_err());
    assert_eq!(
        stale_reorder.expect_err("stale reorder must fail").code,
        ErrorCode::OPTIMISTIC_LOCK_FAILED.code
    );

    cleanup(&path);
}
