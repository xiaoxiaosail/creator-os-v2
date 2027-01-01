//! W1-05 备份恢复集成测试（临时 SQLite 库 + 临时目录）。
//!
//! 覆盖任务卡 §6：备份记录与 manifest、校验值、资产清单、预览风险、校验失败中止、
//! 前置备份后的恢复回滚、恢复后数据与资产一致。
//!
//! 路径全部由临时目录工厂拼接（不写死分隔符，兼容 Windows / Linux CI）；临时目录可
//! 通过 `CREATOR_OS_W1_05_DIR` 注入，便于恢复演练脚本在隔离目录重复执行。

use std::path::PathBuf;
use std::sync::Arc;

use sqlx::SqlitePool;
use uuid::Uuid;

use application::BackupRestoreService;
use domain::port::{BackupOperationsPort, BackupRepository};
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::SqliteBackupRepository;
use infra_sqlite::{BackupPaths, SqliteBackupOperations};
use shared::backup::{
    BackupCreateInput, SCOPE_DATABASE_AND_ASSETS, STATUS_COMPLETED, STATUS_VERIFIED,
};
use shared::pagination::PageRequest;
use shared::trace::TraceId;

fn temp_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CREATOR_OS_W1_05_DIR") {
        let mut base = PathBuf::from(dir);
        base.push(Uuid::new_v4().to_string());
        return base;
    }
    let mut base = std::env::temp_dir();
    base.push(format!("creator-os-w1-05-{}", Uuid::new_v4()));
    base
}

struct Harness {
    pool: Arc<SqlitePool>,
    db_path: PathBuf,
    assets_root: PathBuf,
    backup_root: PathBuf,
    service: BackupRestoreService<SqliteBackupRepository, SqliteBackupOperations>,
    ops: Arc<SqliteBackupOperations>,
    repo: SqliteBackupRepository,
}

async fn setup() -> Harness {
    let data_dir = temp_data_dir();
    let db_path = data_dir.join("creator-os.db");
    let assets_root = data_dir.join("assets");
    let backup_root = data_dir.join("backups");
    std::fs::create_dir_all(&assets_root).expect("create assets root");

    let pool = connect(&db_path)
        .await
        .expect("open temporary sqlite database");
    let runner = MigrationRunner::new("0.0.0-test");
    runner
        .run(&pool)
        .await
        .expect("apply migrations on empty database");
    let pool = Arc::new(pool);

    // 原始标记设置项与资产文件。
    sqlx::query(
        "INSERT INTO system_settings (id, setting_key, setting_value_json, schema_version, updated_at)
         VALUES (?, ?, ?, 1, CURRENT_TIMESTAMP)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind("ui.theme")
    .bind(serde_json::json!("original-dark").to_string())
    .execute(&*pool)
    .await
    .expect("insert marker setting");

    let asset_path = assets_root.join("notes").join("intro.txt");
    std::fs::create_dir_all(asset_path.parent().expect("asset parent"))
        .expect("create asset parent");
    std::fs::write(&asset_path, "original content").expect("write marker asset");

    let paths = BackupPaths {
        database_file: db_path.clone(),
        assets_root: assets_root.clone(),
        backup_root: backup_root.clone(),
    };
    let repo = SqliteBackupRepository::new(pool.clone());
    let ops = SqliteBackupOperations::new(pool.clone(), paths);
    let service = BackupRestoreService::new(repo.clone(), ops.clone());

    Harness {
        pool,
        db_path,
        assets_root,
        backup_root,
        service,
        ops: Arc::new(ops),
        repo,
    }
}

#[tokio::test]
async fn backup_records_manifest_checksum_and_asset_inventory() {
    let harness = setup().await;
    let trace = TraceId::generate();

    let input = BackupCreateInput {
        scope: None,
        reason: Some("integration test".to_string()),
        retention_days: Some(7),
    };
    let result = harness
        .service
        .backup_create(input, &trace)
        .await
        .expect("backup succeeds");

    assert_eq!(result.status, STATUS_VERIFIED);
    assert!(result.database_included);
    assert_eq!(result.asset_count, 1);
    assert!(result.checksum.is_some(), "manifest checksum persisted");
    assert!(result.manifest_reference.is_some());
    assert!(result.verified_at.is_some());

    let page = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    };
    let listed = harness
        .service
        .backup_list(page, &trace)
        .await
        .expect("list backups");
    assert_eq!(listed.total, 1);
    let record = &listed.items[0];
    assert_eq!(
        record.backup_scope,
        Some(SCOPE_DATABASE_AND_ASSETS.to_string())
    );
    assert!(record.backup_size.is_some());
    assert!(record.manifest_reference.is_some());

    // manifest 文件落在备份目录内，且不含绝对路径。
    let manifest_path = harness
        .backup_root
        .join(&result.backup_record_id)
        .join("manifest.json");
    assert!(manifest_path.exists(), "manifest file written");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).expect("read manifest"))
            .expect("manifest parses");
    assert_eq!(
        manifest["scope"],
        serde_json::Value::from(SCOPE_DATABASE_AND_ASSETS)
    );
    assert_eq!(
        manifest["assets"].as_array().expect("assets array").len(),
        1
    );
    assert!(manifest["database"]["checksum_sha256"].is_string());
    assert_eq!(
        manifest["reason"],
        serde_json::Value::from("integration test")
    );
}

#[tokio::test]
async fn restore_reinstates_database_and_assets_after_pre_backup() {
    let harness = setup().await;
    let trace = TraceId::generate();

    let backup = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: None,
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect("initial backup");

    // 变更现场：设置项被改、资产被覆盖、新增一项设置。
    sqlx::query("UPDATE system_settings SET setting_value_json = ? WHERE setting_key = 'ui.theme'")
        .bind(serde_json::json!("changed-light").to_string())
        .execute(&*harness.pool)
        .await
        .expect("mutate setting");
    let asset_path = harness.assets_root.join("notes").join("intro.txt");
    std::fs::write(&asset_path, "changed content").expect("mutate asset");
    sqlx::query(
        "INSERT INTO system_settings (id, setting_key, setting_value_json, schema_version, updated_at)
         VALUES (?, 'editor.mode', ?, 1, CURRENT_TIMESTAMP)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(serde_json::json!("pro").to_string())
    .execute(&*harness.pool)
    .await
    .expect("insert extra setting");

    // 前置备份（恢复前的当前状态快照），复用服务备份管线。
    let pre_backup = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: Some("pre-restore".to_string()),
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect("pre-restore backup");

    // 待恢复的原始备份记录（在关闭连接池前加载）。
    let record = harness
        .repo
        .get_backup(&backup.backup_record_id)
        .await
        .expect("load backup record");

    // 先关闭连接池再执行文件级恢复，避免现场库被占用导致覆盖失败；适配器在数据库
    // 恢复成功后会再次关闭陈旧池并置 restart_required 标记。单库场景下恢复快照会
    // 回滚快照时点之后写入的 backup/restore 元数据（见反馈偏离 11）。
    harness.pool.close().await;

    let report = harness
        .ops
        .restore_backup(&record)
        .await
        .expect("physical restore");
    assert!(
        report.restart_required,
        "database restore invalidates the pool"
    );

    // 重开连接池，校验恢复后的业务数据与资产。
    let reopened = connect(&harness.db_path).await.expect("reopen database");
    let theme: String = sqlx::query_scalar(
        "SELECT setting_value_json FROM system_settings WHERE setting_key = 'ui.theme'",
    )
    .fetch_one(&reopened)
    .await
    .expect("read restored setting");
    assert_eq!(theme, serde_json::json!("original-dark").to_string());

    let extra: Option<String> = sqlx::query_scalar(
        "SELECT setting_value_json FROM system_settings WHERE setting_key = 'editor.mode'",
    )
    .fetch_optional(&reopened)
    .await
    .expect("extra setting absent");
    assert!(
        extra.is_none(),
        "uncommitted setting not in restored snapshot"
    );

    let restored_asset = std::fs::read_to_string(&asset_path).expect("read restored asset");
    assert_eq!(restored_asset, "original content");
    assert_eq!(report.restored_assets, 1);

    // 恢复前自动备份的物理产物与原始备份目录均保留在备份根下（不依赖被快照回滚的元数据表）。
    let pre_backup_manifest = harness
        .backup_root
        .join(&pre_backup.backup_record_id)
        .join("manifest.json");
    assert!(
        pre_backup_manifest.exists(),
        "pre-restore backup artifact retained"
    );
    let original_backup_dir = harness.backup_root.join(&backup.backup_record_id);
    assert!(
        original_backup_dir.exists(),
        "original backup artifact retained"
    );
    reopened.close().await;
}

#[tokio::test]
async fn tampered_backup_is_rejected_before_touching_live_data() {
    let harness = setup().await;
    let trace = TraceId::generate();

    let backup = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: None,
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect("backup");

    // 篡改快照文件内容，破坏哈希一致性。
    let snapshot = harness
        .backup_root
        .join(&backup.backup_record_id)
        .join("snapshot.db");
    let mut tampered = std::fs::read(&snapshot).expect("read snapshot");
    tampered.push(b'x');
    std::fs::write(&snapshot, &tampered).expect("tamper snapshot");

    let record = harness
        .repo
        .get_backup(&backup.backup_record_id)
        .await
        .expect("load record");
    let report = harness
        .ops
        .verify_backup(&record)
        .await
        .expect("verify runs");
    assert!(!report.ok);
    assert!(!report.hash_mismatches.is_empty());

    // 预览必须把风险列出；执行必须在校验阶段中止，原数据保持不变。
    let preview = harness
        .service
        .restore_preview(&backup.backup_record_id, &trace)
        .await
        .expect("preview");
    assert!(!preview.risks.is_empty());

    let err = harness
        .service
        .restore_execute(&backup.backup_record_id, &trace)
        .await
        .expect_err("restore must reject tampered backup");
    assert_eq!(err.code, "HASH_MISMATCH");

    let theme: String = sqlx::query_scalar(
        "SELECT setting_value_json FROM system_settings WHERE setting_key = 'ui.theme'",
    )
    .fetch_one(&*harness.pool)
    .await
    .expect("live setting intact");
    assert_eq!(theme, serde_json::json!("original-dark").to_string());
}

#[tokio::test]
async fn tampered_manifest_is_rejected_by_record_checksum() {
    let harness = setup().await;
    let trace = TraceId::generate();

    let backup = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: None,
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect("backup");

    // 篡改 manifest 字节（改写资产大小），但不改快照/资产实体；记录层校验和必须能发现。
    let manifest_path = harness
        .backup_root
        .join(&backup.backup_record_id)
        .join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).expect("read manifest"))
            .expect("parse manifest");
    manifest["assets"][0]["size_bytes"] = serde_json::Value::from(999_999u64);
    std::fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).expect("serialize tampered manifest"),
    )
    .expect("write tampered manifest");

    let record = harness
        .repo
        .get_backup(&backup.backup_record_id)
        .await
        .expect("load record");
    let report = harness
        .ops
        .verify_backup(&record)
        .await
        .expect("verify runs");
    assert!(!report.ok, "tampered manifest must fail verification");
    assert!(
        report
            .hash_mismatches
            .contains(&"manifest.json".to_string()),
        "manifest checksum mismatch reported: {:?}",
        report.hash_mismatches
    );

    // 执行恢复必须在记录层哈希处中止，现场数据不变。
    let err = harness
        .service
        .restore_execute(&backup.backup_record_id, &trace)
        .await
        .expect_err("restore must reject tampered manifest");
    assert_eq!(err.code, "HASH_MISMATCH");

    let theme: String = sqlx::query_scalar(
        "SELECT setting_value_json FROM system_settings WHERE setting_key = 'ui.theme'",
    )
    .fetch_one(&*harness.pool)
    .await
    .expect("live setting intact");
    assert_eq!(theme, serde_json::json!("original-dark").to_string());
}

#[tokio::test]
async fn restore_execute_service_round_trip_marks_restart_required() {
    let harness = setup().await;
    let trace = TraceId::generate();

    let backup = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: Some("round trip".to_string()),
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect("initial backup");

    // 变更现场：设置项被改、资产被覆盖、新增一项设置。
    sqlx::query("UPDATE system_settings SET setting_value_json = ? WHERE setting_key = 'ui.theme'")
        .bind(serde_json::json!("changed-light").to_string())
        .execute(&*harness.pool)
        .await
        .expect("mutate setting");
    let asset_path = harness.assets_root.join("notes").join("intro.txt");
    std::fs::write(&asset_path, "changed content").expect("mutate asset");

    // 服务级成功链路：前置备份 → 隔离暂存校验 → 物理恢复。
    let result = harness
        .service
        .restore_execute(&backup.backup_record_id, &trace)
        .await
        .expect("service restore succeeds");

    assert_eq!(result.status, STATUS_COMPLETED);
    assert!(result.pre_restore_backup_id.is_some());
    assert!(result.restart_required, "database restore requires restart");

    // 重开新连接池，校验业务数据与资产已还原、多余设置不回潮。
    let reopened = connect(&harness.db_path)
        .await
        .expect("reopen database after restore");
    let theme: String = sqlx::query_scalar(
        "SELECT setting_value_json FROM system_settings WHERE setting_key = 'ui.theme'",
    )
    .fetch_one(&reopened)
    .await
    .expect("read restored setting");
    assert_eq!(theme, serde_json::json!("original-dark").to_string());
    let extra: Option<String> = sqlx::query_scalar(
        "SELECT setting_value_json FROM system_settings WHERE setting_key = 'editor.mode'",
    )
    .fetch_optional(&reopened)
    .await
    .expect("extra setting absent");
    assert!(extra.is_none());
    let restored_asset = std::fs::read_to_string(&asset_path).expect("read restored asset");
    assert_eq!(restored_asset, "original content");
    reopened.close().await;

    // 前置备份物理产物保留在备份根下。
    let pre_backup_manifest = harness
        .backup_root
        .join(
            result
                .pre_restore_backup_id
                .as_ref()
                .expect("pre restore id"),
        )
        .join("manifest.json");
    assert!(
        pre_backup_manifest.exists(),
        "pre-restore backup artifact retained"
    );

    // 池已失效：后续备份/恢复写入被拒绝，错误信封携带 restart_required 标记。
    let guard_err = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: None,
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect_err("write rejected after restore");
    assert_eq!(guard_err.code, "PRECONDITION_FAILED");
    assert_eq!(
        guard_err
            .details
            .and_then(|d| d.get("restart_required").cloned()),
        Some(serde_json::Value::from(true))
    );

    let restore_guard_err = harness
        .service
        .restore_execute(&backup.backup_record_id, &trace)
        .await
        .expect_err("second restore rejected after restore");
    assert_eq!(restore_guard_err.code, "PRECONDITION_FAILED");
}

#[tokio::test]
async fn restore_rejects_manifest_traversal_path() {
    let harness = setup().await;
    let trace = TraceId::generate();

    let backup = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: None,
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect("backup");

    // 篡改 manifest：资产相对路径改为 `..` 穿越，指向资产根之外。
    let manifest_path = harness
        .backup_root
        .join(&backup.backup_record_id)
        .join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).expect("read manifest"))
            .expect("parse manifest");
    manifest["assets"][0]["relative_path"] = serde_json::Value::from("../escape.txt".to_string());
    std::fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).expect("serialize tampered manifest"),
    )
    .expect("write tampered manifest");

    let record = harness
        .repo
        .get_backup(&backup.backup_record_id)
        .await
        .expect("load record");
    let err = harness
        .ops
        .restore_backup(&record)
        .await
        .expect_err("traversal path rejected");
    assert_eq!(err.code, "PATH_NOT_ALLOWED");

    // 资产根之外不得产生恢复产物。
    let escaped = harness
        .assets_root
        .parent()
        .expect("data dir")
        .join("escape.txt");
    assert!(!escaped.exists(), "no file escaped assets root");
}

#[cfg(unix)]
#[tokio::test]
async fn backup_rejects_symlink_asset() {
    let harness = setup().await;
    let trace = TraceId::generate();

    // 在资产根内放一个指向根外目录的符号链接，备份收集必须拒绝跟随。
    let outside =
        std::env::temp_dir().join(format!("creator-os-w1-05-link-target-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&outside).expect("outside target dir");
    let link_path = harness.assets_root.join("links").join("evil");
    std::fs::create_dir_all(link_path.parent().expect("link parent")).expect("link parent dir");
    std::os::unix::fs::symlink(&outside, &link_path).expect("create symlink");

    let err = harness
        .service
        .backup_create(
            BackupCreateInput {
                scope: None,
                reason: None,
                retention_days: None,
            },
            &trace,
        )
        .await
        .expect_err("symlink asset rejected");
    assert_eq!(err.code, "PATH_NOT_ALLOWED");
}
