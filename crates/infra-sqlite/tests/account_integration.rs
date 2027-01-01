//! W2-01 账号 / 平台仓储 SQLite 契约测试（临时库）。
//!
//! 覆盖任务卡 §6：迁移落地四表、平台字典读取、账号 CRUD、唯一约束、乐观锁、归档、
//! 分页、审计落库与 `trace_id` 列。

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use domain::account::{
    AccountAuditPort, AccountListQuery, AccountStatus, CreatorAccount, CreatorAccountRepository,
    PlatformRepository,
};
use infra_sqlite::account::{SqliteCreatorAccountRepository, SqlitePlatformRepository};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::pagination::PageRequest;
use shared::trace::TraceId;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w2-01-{}.db", Uuid::new_v4()));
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

async fn table_exists(pool: &SqlitePool, name: &str) -> bool {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?")
            .bind(name)
            .fetch_optional(pool)
            .await
            .expect("query sqlite_master");
    row.is_some()
}

async fn column_exists(pool: &SqlitePool, table: &str, column: &str) -> bool {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT name FROM pragma_table_info(?)")
        .bind(table)
        .fetch_all(pool)
        .await
        .expect("pragma table_info");
    rows.iter().any(|(name,)| name == column)
}

async fn seed_platform(pool: &SqlitePool, id: &str, code: &str) {
    seed_platform_with_status(pool, id, code, "active").await;
}

async fn seed_platform_with_status(pool: &SqlitePool, id: &str, code: &str, status: &str) {
    sqlx::query(
        "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
         VALUES (?, ?, ?, 'video', ?)",
    )
    .bind(id)
    .bind(code)
    .bind(format!("平台 {code}"))
    .bind(status)
    .execute(pool)
    .await
    .expect("seed platform");
}

fn sample_account(id: &str, platform_id: &str, identifier: &str) -> CreatorAccount {
    let now = "2027-01-01T00:00:00Z".to_owned();
    CreatorAccount {
        id: id.to_owned(),
        name: "测试账号".to_owned(),
        platform_id: platform_id.to_owned(),
        account_identifier: Some(identifier.to_owned()),
        account_type: None,
        homepage_url: None,
        positioning: None,
        content_direction: None,
        target_audience: None,
        content_style: None,
        operation_goal: None,
        business_goal: None,
        update_frequency: None,
        description: None,
        note: None,
        status: AccountStatus::Active,
        revision: 1,
        created_at: now.clone(),
        updated_at: now,
        deleted_at: None,
    }
}

#[tokio::test]
async fn migration_creates_account_tables_and_audit_trace_column() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "platforms",
        "creator_accounts",
        "account_metrics",
        "account_platform_settings",
    ] {
        assert!(table_exists(&pool, table).await, "missing table: {table}");
    }
    assert!(
        column_exists(&pool, "audit_logs", "trace_id").await,
        "audit_logs.trace_id column must exist"
    );

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn platform_repo_lists_active_platforms() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform(&pool, "plat-1", "douyin").await;

    let repo = SqlitePlatformRepository::new(pool.clone());
    let active = repo.list_active().await.expect("list active");
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].platform_code, "douyin");

    let found = repo.find_active_by_id("plat-1").await.expect("find");
    assert!(found.is_some());
    let missing = repo
        .find_active_by_id("no-such")
        .await
        .expect("find missing");
    assert!(missing.is_none());

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn account_create_get_update_archive_roundtrip() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform(&pool, "plat-1", "douyin").await;

    let repo = SqliteCreatorAccountRepository::new(pool.clone());
    let account = sample_account("acc-1", "plat-1", "handle-1");
    repo.create(&account).await.expect("create");

    let loaded = repo
        .find_by_id("acc-1")
        .await
        .expect("find")
        .expect("account exists");
    assert_eq!(loaded.name, "测试账号");
    assert_eq!(loaded.revision, 1);
    assert_eq!(loaded.status, AccountStatus::Active);

    // 编辑：版本号 1 → 2。
    let mut updated = loaded.clone();
    updated.name = "改后名字".to_owned();
    updated.revision = 2;
    let affected = repo.update(&updated, 1).await.expect("update");
    assert_eq!(affected, 1);
    let edited = repo.find_by_id("acc-1").await.expect("find").unwrap();
    assert_eq!(edited.name, "改后名字");
    assert_eq!(edited.revision, 2);

    // 归档：版本号 2 → 3。
    let affected = repo
        .archive("acc-1", 2, "2027-01-01T01:00:00Z")
        .await
        .expect("archive");
    assert_eq!(affected, 1);
    let archived = repo.find_by_id("acc-1").await.expect("find").unwrap();
    assert_eq!(archived.status, AccountStatus::Archived);
    assert!(archived.deleted_at.is_some());

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn duplicate_platform_identifier_is_conflict() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform(&pool, "plat-1", "douyin").await;

    let repo = SqliteCreatorAccountRepository::new(pool.clone());
    repo.create(&sample_account("acc-1", "plat-1", "handle-1"))
        .await
        .expect("first create");
    let err = repo
        .create(&sample_account("acc-2", "plat-1", "handle-1"))
        .await
        .expect_err("duplicate must fail");
    assert_eq!(err.code, "CONFLICT");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn stale_revision_update_affects_zero_rows() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform(&pool, "plat-1", "douyin").await;

    let repo = SqliteCreatorAccountRepository::new(pool.clone());
    repo.create(&sample_account("acc-1", "plat-1", "handle-1"))
        .await
        .expect("create");

    let mut updated = sample_account("acc-1", "plat-1", "handle-1");
    updated.revision = 2;
    let affected = repo.update(&updated, 99).await.expect("update");
    assert_eq!(affected, 0, "stale revision must not match any row");

    let affected = repo
        .archive("acc-1", 99, "2027-01-01T01:00:00Z")
        .await
        .expect("archive");
    assert_eq!(affected, 0);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn list_filters_and_paginates() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform(&pool, "plat-1", "douyin").await;
    seed_platform(&pool, "plat-2", "xiaohongshu").await;

    let repo = SqliteCreatorAccountRepository::new(pool.clone());
    for i in 0..3 {
        let account = sample_account(&format!("acc-{i}"), "plat-1", &format!("handle-{i}"));
        repo.create(&account).await.expect("seed account");
    }
    let other = sample_account("acc-9", "plat-2", "handle-9");
    repo.create(&other).await.expect("seed other platform");

    let page = PageRequest {
        page: Some(1),
        page_size: Some(2),
        sort_by: None,
        sort_order: None,
    }
    .validated(&TraceId::generate())
    .expect("page");

    let by_platform = repo
        .list(
            &AccountListQuery {
                platform_id: Some("plat-1".to_owned()),
                status: None,
            },
            &page,
        )
        .await
        .expect("list");
    assert_eq!(by_platform.total, 3);
    assert_eq!(by_platform.items.len(), 2);

    let archived = repo
        .list(
            &AccountListQuery {
                platform_id: None,
                status: Some(AccountStatus::Archived),
            },
            &page,
        )
        .await
        .expect("list");
    assert_eq!(archived.total, 0);

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn audit_repo_persists_entry_with_trace_id() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let audit = SqliteAuditRepository::new(pool.clone());
    let trace = TraceId::generate();
    let entry = AuditEntry::new(
        ActorType::User,
        "account.create",
        "creator_account",
        OperationStatus::Success,
        None,
        Some(serde_json::json!({ "id": "acc-1", "name": "测试账号" })),
    )
    .with_resource_id("acc-1")
    .with_trace_id(trace.as_str());

    audit.record(entry).await.expect("record audit");

    let row: Option<(String, String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT action_type, resource_type, resource_id, trace_id FROM audit_logs")
            .fetch_optional(&pool)
            .await
            .expect("query audit");
    let (action, resource_type, resource_id, persisted_trace) = row.expect("audit row exists");
    assert_eq!(action, "account.create");
    assert_eq!(resource_type, "creator_account");
    assert_eq!(resource_id.as_deref(), Some("acc-1"));
    assert_eq!(persisted_trace.as_deref(), Some(trace.as_str()));

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn inactive_platform_is_excluded_from_dictionary() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_platform(&pool, "plat-1", "douyin").await;
    seed_platform_with_status(&pool, "plat-2", "xiaohongshu", "inactive").await;

    let repo = SqlitePlatformRepository::new(pool.clone());
    let active = repo.list_active().await.expect("list active");
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].platform_code, "douyin");

    let inactive = repo
        .find_active_by_id("plat-2")
        .await
        .expect("find inactive");
    assert!(inactive.is_none());
    let missing = repo.find_active_by_id("plat-1").await.expect("find active");
    assert!(missing.is_some());

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn account_with_unknown_platform_maps_foreign_key_violation() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    let repo = SqliteCreatorAccountRepository::new(pool.clone());
    let err = repo
        .create(&sample_account("acc-1", "no-such-platform", "handle-1"))
        .await
        .expect_err("foreign key violation must fail");
    assert_eq!(err.code, "PRECONDITION_FAILED");

    drop(pool);
    cleanup(&path);
}
