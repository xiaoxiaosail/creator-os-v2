//! W1-04 系统域仓储集成测试（临时 SQLite 库）。
//!
//! 覆盖任务卡 §6：设置读写、审计落库、日志/审计/通知/迁移列表、通知已读、
//! 脱敏读路径、错误码（未知通知 NOT_FOUND、非法日志级别 VALIDATION_FAILED）。

use std::path::PathBuf;
use std::sync::Arc;

use sqlx::SqlitePool;
use uuid::Uuid;

use domain::port::{
    AuditLogRepository, MigrationRepository, NotificationRepository, SystemLogRepository,
    SystemSettingsRepository,
};
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{
    SqliteAuditLogRepository, SqliteMigrationRepository, SqliteNotificationRepository,
    SqliteSettingsRepository, SqliteSystemLogRepository,
};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::pagination::PageRequest;
use shared::system::SettingUpdateItem;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w1-04-{}.db", Uuid::new_v4()));
    path
}

async fn apply_all(path: &std::path::Path) -> SqlitePool {
    let pool = connect(path).await.expect("open temporary sqlite database");
    let runner = MigrationRunner::new("0.0.0-test");
    runner
        .run(&pool)
        .await
        .expect("apply migrations on empty database");
    pool
}

fn cleanup(path: &std::path::Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.to_path_buf();
        file.set_extension(format!("db{}", suffix));
        let _ = std::fs::remove_file(file);
    }
}

#[tokio::test]
async fn settings_update_persists_setting_and_audit_row() {
    let path = temp_db_path();
    let pool = Arc::new(apply_all(&path).await);

    let settings = SqliteSettingsRepository::new(pool.clone());
    let items = vec![SettingUpdateItem {
        key: "ui.theme".to_string(),
        value: serde_json::json!("dark"),
    }];
    let audit = AuditEntry::new(
        ActorType::User,
        "system.setting.update",
        "system_setting",
        OperationStatus::Success,
        None,
        Some(serde_json::json!({ "ui.theme": "dark" })),
    );

    settings
        .update(&items, &audit)
        .await
        .expect("upsert setting and audit row");

    let entries = settings.list().await.expect("list settings");
    let entry = entries
        .iter()
        .find(|e| e.key == "ui.theme")
        .expect("stored setting present");
    assert_eq!(entry.value, serde_json::json!("dark"));

    let (audit_count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_logs WHERE action_type = 'system.setting.update'",
    )
    .fetch_one(&*pool)
    .await
    .expect("count audit rows");
    assert_eq!(
        audit_count, 1,
        "one audit row must be persisted in the same boundary"
    );

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn setting_value_is_redacted_on_read() {
    let path = temp_db_path();
    let pool = Arc::new(apply_all(&path).await);

    let settings = SqliteSettingsRepository::new(pool.clone());
    let items = vec![SettingUpdateItem {
        key: "ui.theme".to_string(),
        value: serde_json::json!({ "api_key": "sk-forged-redaction", "name": "ok" }),
    }];
    let audit = AuditEntry::new(
        ActorType::User,
        "system.setting.update",
        "system_setting",
        OperationStatus::Success,
        None,
        None,
    );
    settings.update(&items, &audit).await.expect("upsert");

    let entries = settings.list().await.expect("list settings");
    let entry = entries
        .iter()
        .find(|e| e.key == "ui.theme")
        .expect("stored setting present");
    assert_eq!(entry.value["api_key"], serde_json::json!("<redacted>"));
    assert_eq!(entry.value["name"], serde_json::json!("ok"));

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn system_log_list_filters_by_level_and_rejects_unknown_level() {
    let path = temp_db_path();
    let pool = Arc::new(apply_all(&path).await);

    for (level, module) in [("info", "boot"), ("debug", "scan")] {
        sqlx::query(
            "INSERT INTO system_logs (id, log_level, module_name, event_code, message, created_at)
             VALUES (?, ?, ?, 'test', 'message', CURRENT_TIMESTAMP)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(level)
        .bind(module)
        .execute(&*pool)
        .await
        .expect("insert system log");
    }

    let logs = SqliteSystemLogRepository::new(pool.clone());
    let page = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    };
    let info = logs
        .list(
            Some("INFO"),
            &page.validated(&shared::trace::TraceId::generate()).unwrap(),
        )
        .await
        .expect("list info logs");
    assert_eq!(info.total, 1);
    assert_eq!(info.items[0].module_name, "boot");

    let err = logs
        .list(
            Some("VERBOSE"),
            &page.validated(&shared::trace::TraceId::generate()).unwrap(),
        )
        .await
        .expect_err("unknown level must be rejected");
    assert_eq!(err.code, "VALIDATION_FAILED");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn audit_log_list_reads_back_redacted_snapshots() {
    let path = temp_db_path();
    let pool = Arc::new(apply_all(&path).await);

    sqlx::query(
        "INSERT INTO audit_logs
            (id, actor_type, action_type, resource_type, operation_status, after_snapshot_json, created_at)
         VALUES (?, 'user', 'project.update', 'content_project', 'success', ?, CURRENT_TIMESTAMP)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(serde_json::json!({ "title": "keep", "token": "ghp_forged123" }).to_string())
    .execute(&*pool)
    .await
    .expect("insert audit row");

    let audits = SqliteAuditLogRepository::new(pool.clone());
    let page = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    };
    let result = audits
        .list(
            None,
            None,
            &page.validated(&shared::trace::TraceId::generate()).unwrap(),
        )
        .await
        .expect("list audit rows");
    assert_eq!(result.total, 1);
    let after = result.items[0]
        .after_snapshot
        .as_ref()
        .expect("after snapshot");
    assert_eq!(after["token"], serde_json::json!("<redacted>"));
    assert_eq!(after["title"], serde_json::json!("keep"));

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn notification_list_mark_read_and_unread_count() {
    let path = temp_db_path();
    let pool = Arc::new(apply_all(&path).await);

    let notification_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO notifications (id, notification_type, title, body, created_at)
         VALUES (?, 'task_completed', '任务完成', '文案已生成', CURRENT_TIMESTAMP)",
    )
    .bind(&notification_id)
    .execute(&*pool)
    .await
    .expect("insert notification");

    let notifications = SqliteNotificationRepository::new(pool.clone());
    let page = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    };
    let validated = page.validated(&shared::trace::TraceId::generate()).unwrap();

    let all = notifications
        .list(false, &validated)
        .await
        .expect("list all");
    assert_eq!(all.total, 1);
    let unread = notifications.unread_count().await.expect("unread count");
    assert_eq!(unread, 1);

    notifications
        .mark_read(&notification_id)
        .await
        .expect("mark read");
    assert_eq!(
        notifications
            .unread_count()
            .await
            .expect("unread count after read"),
        0
    );

    let unknown = notifications
        .mark_read(&Uuid::new_v4().to_string())
        .await
        .expect_err("unknown notification must fail");
    assert_eq!(unknown.code, "NOT_FOUND");

    drop(pool);
    cleanup(&path);
}

#[tokio::test]
async fn migration_list_and_database_status() {
    let path = temp_db_path();
    let pool = Arc::new(apply_all(&path).await);

    let migrations = SqliteMigrationRepository::new(pool.clone());
    let status = migrations.database_status().await.expect("database status");
    assert!(status.reachable);
    assert_eq!(status.engine, "sqlite");
    assert!(status.migration_count >= 7);
    assert_eq!(status.failed_migrations, 0);
    assert!(status.schema_version >= 7);

    let page = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    };
    let list = migrations
        .list(&page.validated(&shared::trace::TraceId::generate()).unwrap())
        .await
        .expect("list migrations");
    assert_eq!(list.total, status.migration_count);
    assert!(!list.items.is_empty());

    // 状态 DTO 不得携带数据库文件路径（docs/16 §3.1）。
    let json = serde_json::to_value(&status).expect("serialize status");
    assert!(json.get("db_path").is_none());
    assert!(json.get("file_path").is_none());

    drop(pool);
    cleanup(&path);
}
