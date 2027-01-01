//! W2-10 制作记录与版本 SQLite 契约测试（临时库）。
//!
//! 覆盖任务卡 §6：版本创建 / 恢复新版本（历史版本不被覆盖）、成片素材关联回读、
//! 成本金额（最小货币单位整数）与耗时存取、状态机校验。

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use application::{
    CreateProductionInput, NewProductionVersionInput, ProductionService,
    UpdateProductionRecordInput,
};
use infra_sqlite::asset::SqliteAssetRepository;
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::production::SqliteProductionRepository;
use infra_sqlite::project::SqliteProjectRepository;
use shared::error::ErrorCode;
use shared::trace::TraceId;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-10-{}.db", Uuid::new_v4()));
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

fn production_service(
    pool: &SqlitePool,
) -> ProductionService<
    SqliteProductionRepository,
    SqliteProjectRepository,
    SqliteAssetRepository,
    SqliteAuditRepository,
> {
    ProductionService::new(
        SqliteProductionRepository::new(pool.clone()),
        SqliteProjectRepository::new(pool.clone()),
        SqliteAssetRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    )
}

/// 种子平台 / 账号 / 项目 / 素材（直接写临时库，仅测试夹具）。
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
    // 剪辑工程文件。
    sqlx::query(
        "INSERT INTO assets
            (id, file_name, original_file_name, mime_type, file_size, media_type,
             storage_status, created_at, updated_at)
         VALUES (?, ?, ?, 'application/octet-stream', 2048, 'other', 'offline',
                 CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .bind("asset-1")
    .bind("project-1.draft")
    .bind("project-1.draft")
    .execute(pool)
    .await
    .expect("seed edit asset");
    // 成片视频文件。
    sqlx::query(
        "INSERT INTO assets
            (id, file_name, original_file_name, mime_type, file_size, media_type,
             storage_status, created_at, updated_at)
         VALUES (?, ?, ?, 'video/mp4', 5242880, 'video', 'offline',
                 CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .bind("asset-2")
    .bind("final-1.mp4")
    .bind("final-1.mp4")
    .execute(pool)
    .await
    .expect("seed final asset");
}

#[tokio::test]
async fn create_record_and_versions_link_assets_read_back_cost() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = production_service(&pool);
    let trace = TraceId::generate();

    let record = service
        .create(
            CreateProductionInput {
                project_id: "proj-1".to_owned(),
                production_type: "editing".to_owned(),
                production_status: None,
                shooting_date: None,
                location: Some("村口工地".to_owned()),
                needs_retake: Some(false),
                duration_ms: Some(3_600_000),
                cost_minor: Some(12850),
                currency_code: Some("CNY".to_owned()),
                notes: Some("首条成片".to_owned()),
                started_at: None,
                completed_at: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create production record");

    // 剪辑工程版本 v1。
    let v1 = service
        .create_version(
            NewProductionVersionInput {
                production_record_id: record.id.clone(),
                asset_id: "asset-1".to_owned(),
                version_type: "edit".to_owned(),
                change_summary: Some("初剪".to_owned()),
                restored_from_version_id: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create edit version");
    assert_eq!(v1.version_number, 1);
    assert_eq!(v1.version_type.as_str(), "edit");

    // 成片版本 v2，关联成片素材。
    let v2 = service
        .create_version(
            NewProductionVersionInput {
                production_record_id: record.id.clone(),
                asset_id: "asset-2".to_owned(),
                version_type: "final".to_owned(),
                change_summary: Some("导出成片".to_owned()),
                restored_from_version_id: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create final version");
    assert_eq!(v2.version_number, 2);
    assert_eq!(v2.version_type.as_str(), "final");

    let (saved, versions) = service
        .get_detail(&record.id, &trace)
        .await
        .expect("get record detail");

    // 成本以最小货币单位整数回读，未被浮点改写。
    assert_eq!(saved.cost_minor, Some(12850));
    assert_eq!(saved.currency_code, Some("CNY".to_owned()));
    assert_eq!(saved.duration_ms, Some(3_600_000));
    assert_eq!(saved.location, Some("村口工地".to_owned()));
    assert!(!saved.needs_retake);

    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].id, v1.id);
    assert_eq!(versions[0].asset_id, "asset-1");
    assert_eq!(versions[1].id, v2.id);
    assert_eq!(versions[1].asset_id, "asset-2");

    cleanup(&path);
}

#[tokio::test]
async fn restore_version_creates_new_without_overwriting_history() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = production_service(&pool);
    let trace = TraceId::generate();

    let record = service
        .create(
            CreateProductionInput {
                project_id: "proj-1".to_owned(),
                production_type: "shooting".to_owned(),
                production_status: None,
                shooting_date: Some("2027-01-05".to_owned()),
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
        .expect("create record");

    let v1 = service
        .create_version(
            NewProductionVersionInput {
                production_record_id: record.id.clone(),
                asset_id: "asset-1".to_owned(),
                version_type: "edit".to_owned(),
                change_summary: Some("初剪".to_owned()),
                restored_from_version_id: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create version 1");

    // 基于 v1 恢复为新版本；历史版本不被覆盖。
    let v2 = service
        .create_version(
            NewProductionVersionInput {
                production_record_id: record.id.clone(),
                asset_id: "asset-2".to_owned(),
                version_type: "final".to_owned(),
                change_summary: Some("恢复 v1 后导出".to_owned()),
                restored_from_version_id: Some(v1.id.clone()),
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("restore as new version");
    assert_eq!(v2.version_number, 2);
    assert_eq!(v2.restored_from_version_id, Some(v1.id.clone()));

    let (_, versions) = service
        .get_detail(&record.id, &trace)
        .await
        .expect("get detail after restore");
    assert_eq!(versions.len(), 2);

    // v1 保持原样：类型与素材关联不被 v2 覆盖。
    let v1_after = versions
        .iter()
        .find(|v| v.id == v1.id)
        .expect("v1 still present");
    assert_eq!(v1_after.version_type.as_str(), "edit");
    assert_eq!(v1_after.asset_id, "asset-1");
    assert_eq!(v1_after.restored_from_version_id, None);

    cleanup(&path);
}

#[tokio::test]
async fn cost_duration_and_reference_validation() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = production_service(&pool);
    let trace = TraceId::generate();

    // 负数成本 → 校验失败。
    let negative_cost = service
        .create(
            CreateProductionInput {
                project_id: "proj-1".to_owned(),
                production_type: "editing".to_owned(),
                production_status: None,
                shooting_date: None,
                location: None,
                needs_retake: None,
                duration_ms: None,
                cost_minor: Some(-1),
                currency_code: Some("CNY".to_owned()),
                notes: None,
                started_at: None,
                completed_at: None,
                created_by: None,
            },
            &trace,
        )
        .await;
    assert!(negative_cost.is_err());
    assert_eq!(
        negative_cost.expect_err("negative cost must fail").code,
        ErrorCode::VALIDATION_FAILED.code
    );

    // 有成本但缺币种 → 校验失败。
    let missing_currency = service
        .create(
            CreateProductionInput {
                project_id: "proj-1".to_owned(),
                production_type: "editing".to_owned(),
                production_status: None,
                shooting_date: None,
                location: None,
                needs_retake: None,
                duration_ms: None,
                cost_minor: Some(100),
                currency_code: None,
                notes: None,
                started_at: None,
                completed_at: None,
                created_by: None,
            },
            &trace,
        )
        .await;
    assert!(missing_currency.is_err());
    assert_eq!(
        missing_currency
            .expect_err("missing currency must fail")
            .code,
        ErrorCode::VALIDATION_FAILED.code
    );

    // 负数耗时 → 校验失败。
    let negative_duration = service
        .create(
            CreateProductionInput {
                project_id: "proj-1".to_owned(),
                production_type: "editing".to_owned(),
                production_status: None,
                shooting_date: None,
                location: None,
                needs_retake: None,
                duration_ms: Some(-1),
                cost_minor: None,
                currency_code: None,
                notes: None,
                started_at: None,
                completed_at: None,
                created_by: None,
            },
            &trace,
        )
        .await;
    assert!(negative_duration.is_err());
    assert_eq!(
        negative_duration
            .expect_err("negative duration must fail")
            .code,
        ErrorCode::VALIDATION_FAILED.code
    );

    // 不存在的项目 → PROJECT_NOT_FOUND。
    let missing_project = service
        .create(
            CreateProductionInput {
                project_id: "missing-project".to_owned(),
                production_type: "editing".to_owned(),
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
        .await;
    assert!(missing_project.is_err());
    assert_eq!(
        missing_project.expect_err("missing project must fail").code,
        ErrorCode::PROJECT_NOT_FOUND.code
    );

    // 记录存在但素材不存在 → NOT_FOUND（外键与服务层双重校验）。
    let record = service
        .create(
            CreateProductionInput {
                project_id: "proj-1".to_owned(),
                production_type: "editing".to_owned(),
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
        .expect("create record");
    let missing_asset = service
        .create_version(
            NewProductionVersionInput {
                production_record_id: record.id.clone(),
                asset_id: "missing-asset".to_owned(),
                version_type: "final".to_owned(),
                change_summary: None,
                restored_from_version_id: None,
                created_by: None,
            },
            &trace,
        )
        .await;
    assert!(missing_asset.is_err());
    assert_eq!(
        missing_asset.expect_err("missing asset must fail").code,
        ErrorCode::NOT_FOUND.code
    );

    cleanup(&path);
}

#[tokio::test]
async fn status_follows_state_machine() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_fixtures(&pool).await;
    let service = production_service(&pool);
    let trace = TraceId::generate();

    let record = service
        .create(
            CreateProductionInput {
                project_id: "proj-1".to_owned(),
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
        .expect("create record");
    assert_eq!(record.production_status.as_str(), "planned");

    // planned → in_progress 合法。
    let in_progress = service
        .update_record(
            UpdateProductionRecordInput {
                id: record.id.clone(),
                production_status: Some("in_progress".to_owned()),
                shooting_date: None,
                location: None,
                needs_retake: None,
                duration_ms: None,
                cost_minor: None,
                currency_code: None,
                notes: None,
                started_at: None,
                completed_at: None,
            },
            &trace,
        )
        .await
        .expect("transition to in_progress");
    assert_eq!(in_progress.production_status.as_str(), "in_progress");

    // in_progress → completed 合法。
    let completed = service
        .update_record(
            UpdateProductionRecordInput {
                id: record.id.clone(),
                production_status: Some("completed".to_owned()),
                shooting_date: None,
                location: None,
                needs_retake: None,
                duration_ms: None,
                cost_minor: None,
                currency_code: None,
                notes: None,
                started_at: None,
                completed_at: None,
            },
            &trace,
        )
        .await
        .expect("transition to completed");
    assert_eq!(completed.production_status.as_str(), "completed");

    // completed 为终态：回退 in_progress 非法。
    let illegal = service
        .update_record(
            UpdateProductionRecordInput {
                id: record.id.clone(),
                production_status: Some("in_progress".to_owned()),
                shooting_date: None,
                location: None,
                needs_retake: None,
                duration_ms: None,
                cost_minor: None,
                currency_code: None,
                notes: None,
                started_at: None,
                completed_at: None,
            },
            &trace,
        )
        .await;
    assert!(illegal.is_err());
    assert_eq!(
        illegal.expect_err("illegal transition must fail").code,
        ErrorCode::INVALID_STATE.code
    );

    cleanup(&path);
}
