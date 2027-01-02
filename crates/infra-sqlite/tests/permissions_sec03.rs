//! W2-12 SEC-03 权限收尾测试（docs/16 §3.1、§5.2、§10；docs/15 §9.1/9.2）。
//!
//! - Unix：断言数据库文件 0600、应用创建父目录 0700；备份目录 0700，快照 / manifest /
//!   备份资产副本 / 恢复暂存与恢复落地文件 0600。
//! - Windows：POSIX 权限位不适用，仅断言文件存在且可读写（W2-12 §5.2），不声称在
//!   Windows 校验过 0600。

use std::path::PathBuf;
use std::sync::Arc;

use sqlx::SqlitePool;
use uuid::Uuid;

use application::BackupRestoreService;
#[cfg(not(unix))]
use domain::port::{BackupOperationsPort, BackupRepository};
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::SqliteBackupRepository;
use infra_sqlite::{BackupPaths, SqliteBackupOperations};
use shared::backup::BackupCreateInput;
use shared::trace::TraceId;

fn temp_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CREATOR_OS_W2_12_DIR") {
        let mut base = PathBuf::from(dir);
        base.push(Uuid::new_v4().to_string());
        return base;
    }
    let mut base = std::env::temp_dir();
    base.push(format!("creator-os-w2-12-{}", Uuid::new_v4()));
    base
}

struct Harness {
    pool: Arc<SqlitePool>,
    db_path: PathBuf,
    assets_root: PathBuf,
    backup_root: PathBuf,
    service: BackupRestoreService<SqliteBackupRepository, SqliteBackupOperations>,
    #[cfg(not(unix))]
    ops: Arc<SqliteBackupOperations>,
    #[cfg(not(unix))]
    repo: SqliteBackupRepository,
}

async fn setup() -> Harness {
    let data_dir = temp_data_dir();
    let db_path = data_dir.join("creator-os.db");
    let assets_root = data_dir.join("assets");
    let backup_root = data_dir.join("backups");

    // 连接前不预创建数据目录：由连接流程创建父目录，便于断言应用创建目录的权限。
    let pool = connect(&db_path)
        .await
        .expect("open temporary sqlite database");
    let runner = MigrationRunner::new("0.0.0-test");
    runner
        .run(&pool)
        .await
        .expect("apply migrations on empty database");
    let pool = Arc::new(pool);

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

    std::fs::create_dir_all(assets_root.join("notes")).expect("create asset parent");
    let asset_path = assets_root.join("notes").join("intro.txt");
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
        #[cfg(not(unix))]
        ops: Arc::new(ops),
        #[cfg(not(unix))]
        repo,
    }
}

#[cfg(unix)]
fn mode_of(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[cfg(unix)]
#[tokio::test]
async fn sec03_db_and_backup_files_are_0600_on_unix() {
    let harness = setup().await;

    // 数据库文件 0600；连接流程创建的父目录 0700。
    assert_eq!(mode_of(&harness.db_path), 0o600);
    let data_dir = harness.db_path.parent().expect("db parent");
    assert_eq!(mode_of(data_dir), 0o700);

    let trace = TraceId::generate();
    let result = harness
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
        .expect("backup succeeds");

    let backup_dir = harness.backup_root.join(&result.backup_record_id);
    // 备份目录 0700；快照、manifest、备份资产副本 0600。
    assert_eq!(mode_of(&backup_dir), 0o700);
    assert_eq!(mode_of(&backup_dir.join("manifest.json")), 0o600);
    assert_eq!(mode_of(&backup_dir.join("snapshot.db")), 0o600);
    let asset_copy = backup_dir.join("assets").join("notes").join("intro.txt");
    assert_eq!(mode_of(&asset_copy), 0o600);
}

#[cfg(unix)]
#[tokio::test]
async fn sec03_restore_lands_0600_files_on_unix() {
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

    // 变更现场后走服务级恢复：内部先写恢复前自动备份，再隔离暂存校验后物理恢复。
    sqlx::query("UPDATE system_settings SET setting_value_json = ? WHERE setting_key = 'ui.theme'")
        .bind(serde_json::json!("changed-light").to_string())
        .execute(&*harness.pool)
        .await
        .expect("mutate setting");
    std::fs::write(
        harness.assets_root.join("notes").join("intro.txt"),
        "changed content",
    )
    .expect("mutate asset");

    let result = harness
        .service
        .restore_execute(&backup.backup_record_id, &trace)
        .await
        .expect("service restore succeeds");
    assert!(result.restart_required);

    // 恢复落地的数据库文件与资产副本 0600。
    assert_eq!(mode_of(&harness.db_path), 0o600);
    assert_eq!(
        mode_of(&harness.assets_root.join("notes").join("intro.txt")),
        0o600
    );

    // 恢复前自动备份目录与文件同样 0700 / 0600。
    let pre_backup_id = result.pre_restore_backup_id.expect("pre-restore backup id");
    let pre_dir = harness.backup_root.join(&pre_backup_id);
    assert_eq!(mode_of(&pre_dir), 0o700);
    assert_eq!(mode_of(&pre_dir.join("manifest.json")), 0o600);
    assert_eq!(mode_of(&pre_dir.join("snapshot.db")), 0o600);
}

#[cfg(not(unix))]
#[tokio::test]
async fn sec03_files_are_accessible_on_windows() {
    let harness = setup().await;
    assert!(harness.db_path.exists(), "database file exists");

    let trace = TraceId::generate();
    let result = harness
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
        .expect("backup succeeds");

    let backup_dir = harness.backup_root.join(&result.backup_record_id);
    let manifest = backup_dir.join("manifest.json");
    let snapshot = backup_dir.join("snapshot.db");
    assert!(manifest.exists(), "manifest written");
    assert!(snapshot.exists(), "snapshot written");
    std::fs::read(&snapshot).expect("snapshot readable");

    let record = harness
        .repo
        .get_backup(&result.backup_record_id)
        .await
        .expect("load backup record");
    harness.pool.close().await;
    harness
        .ops
        .restore_backup(&record)
        .await
        .expect("physical restore succeeds");
    assert!(harness.db_path.exists(), "restored database file exists");
    assert!(
        harness.assets_root.join("notes").join("intro.txt").exists(),
        "restored asset exists"
    );
}
