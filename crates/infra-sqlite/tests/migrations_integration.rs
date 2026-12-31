//! W1-02 迁移框架集成测试（临时 SQLite 库）。
//!
//! 覆盖任务卡 §6：空库升级、重复升级幂等、checksum 不匹配拒绝。

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::SqliteError;

/// 本卡迁移应创建的全部表（docs/04 §5.14、§5.13、§13.2、V1.2.8）。
const EXPECTED_TABLES: &[&str] = &[
    "database_migrations",
    "system_settings",
    "system_logs",
    "audit_logs",
    "backup_records",
    "restore_records",
    "idempotency_keys",
    "outbox_events",
    "background_jobs",
    "workflow_definitions",
    "workflow_runs",
    "workflow_step_runs",
    "users",
    "roles",
    "permissions",
    "user_roles",
    "role_permissions",
];

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w1-02-{}.db", Uuid::new_v4()));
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

async fn table_exists(pool: &SqlitePool, name: &str) -> bool {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?")
            .bind(name)
            .fetch_optional(pool)
            .await
            .expect("query sqlite_master");
    row.is_some()
}

async fn migration_row_count(pool: &SqlitePool) -> i64 {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM database_migrations")
        .fetch_one(pool)
        .await
        .expect("count migrations");
    count
}

async fn success_row_count(pool: &SqlitePool) -> i64 {
    let (count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM database_migrations WHERE execution_status = 'success'",
    )
    .fetch_one(pool)
    .await
    .expect("count successful migrations");
    count
}

fn cleanup(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.to_path_buf();
        file.set_extension(format!("db{}", suffix));
        let _ = std::fs::remove_file(file);
    }
}

#[tokio::test]
async fn empty_db_applies_all_migrations() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in EXPECTED_TABLES {
        assert!(table_exists(&pool, table).await, "missing table: {table}");
    }

    let total = migration_row_count(&pool).await;
    let success = success_row_count(&pool).await;
    assert!(total >= 1, "at least one migration must be recorded");
    assert_eq!(
        success, total,
        "every migration must be recorded as success"
    );

    // 每条记录必须带 checksum、应用版本与数据库引擎。
    let (missing_meta,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM database_migrations
         WHERE length(checksum) = 0 OR app_version IS NULL OR database_engine IS NULL",
    )
    .fetch_one(&pool)
    .await
    .expect("check recorded metadata");
    assert_eq!(
        missing_meta, 0,
        "migration record missing checksum/app_version/engine"
    );

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn second_run_is_idempotent() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let first_count = migration_row_count(&pool).await;
    let first_successful = success_row_count(&pool).await;

    // 第二次升级：已成功且 checksum 匹配的迁移必须全部跳过，不产生重复记录。
    let runner = MigrationRunner::new("0.0.0-test");
    let summaries = runner
        .run(&pool)
        .await
        .expect("second migration run must succeed");
    assert_eq!(
        summaries.len(),
        usize::try_from(first_count).unwrap_or_default(),
        "second run should report every already-applied migration"
    );

    assert_eq!(
        migration_row_count(&pool).await,
        first_count,
        "rows must not be duplicated"
    );
    assert_eq!(
        success_row_count(&pool).await,
        first_successful,
        "success state must be unchanged"
    );

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn checksum_mismatch_is_rejected() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    // 篡改已落地迁移的 checksum，模拟“已执行迁移脚本被修改”。
    sqlx::query(
        "UPDATE database_migrations SET checksum = 'tampered-checksum' WHERE migration_version = 1",
    )
    .execute(&pool)
    .await
    .expect("tamper recorded checksum");

    let runner = MigrationRunner::new("0.0.0-test");
    let result = runner.run(&pool).await;

    match result {
        Err(SqliteError::ChecksumMismatch { version, .. }) => {
            assert_eq!(version, 1, "mismatch must be reported on version 1");
        }
        other => panic!("expected ChecksumMismatch, got {other:?}"),
    }

    drop(pool);
    cleanup(&path);
}
