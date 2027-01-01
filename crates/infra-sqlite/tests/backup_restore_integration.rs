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
    BackupCreateInput, NewRestoreRecord, SCOPE_DATABASE_AND_ASSETS, STATUS_VERIFIED,
    VERIFICATION_OK,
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

    // 恢复记录先在持有连接池的状态下落库，随后关闭连接池再执行文件级恢复
    // （热替换由后续启动/Worker 生命周期接线，本卡验证隔离目录内的恢复机制与数据一致性）。
    let record = harness
        .repo
        .get_backup(&backup.backup_record_id)
        .await
        .expect("load backup record");
    let restore_id = Uuid::new_v4().to_string();
    let new_restore = NewRestoreRecord {
        id: restore_id.clone(),
        backup_record_id: record.id.clone(),
        pre_restore_backup_id: Some(pre_backup.backup_record_id.clone()),
        restore_target: record
            .backup_scope
            .clone()
            .unwrap_or_else(|| SCOPE_DATABASE_AND_ASSETS.to_string()),
        operator_id: None,
    };
    harness
        .repo
        .insert_restore(&new_restore)
        .await
        .expect("insert restore record");

    harness.pool.close().await;

    let report = harness
        .ops
        .restore_backup(&record)
        .await
        .expect("physical restore");

    // 重开连接池，回写完成状态并校验恢复结果。
    let reopened = connect(&harness.db_path).await.expect("reopen database");
    let reopened_repo = SqliteBackupRepository::new(Arc::new(reopened.clone()));
    reopened_repo
        .mark_restore_completed(&restore_id, VERIFICATION_OK, report.restored_schema_version)
        .await
        .expect("mark restore completed");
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

    let restore_status: String =
        sqlx::query_scalar("SELECT restore_status FROM restore_records WHERE id = ?")
            .bind(&restore_id)
            .fetch_one(&reopened)
            .await
            .expect("restore record row");
    assert_eq!(restore_status, "completed");

    let backup_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM backup_records")
        .fetch_one(&reopened)
        .await
        .expect("backup count");
    assert_eq!(backup_count, 2, "original backup + pre-restore backup");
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
