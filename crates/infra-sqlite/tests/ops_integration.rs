//! W6-03 发布 / 运营域仓储 / 服务集成测试（真实 SQLite 空库 + 迁移 + 服务装配）。
//!
//! 覆盖卡面 §6 验收：账号归属平台校验、快照 / 观测只追加不覆盖、缺失值以 NULL / 文本承载不填 0、
//! 导入预演错误行报告、幂等提交保留原始观测、指标未定义拒绝、报告首版本、汇总计数真实。

use std::path::PathBuf;

use application::{
    CreateObservationInput, CreatePublishRecordInput, CreateReportInput, CreateSnapshotInput,
    OpsService, PreviewObservationRow,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::ops::SqliteOpsRepository;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w6-03-{}.db", Uuid::new_v4()));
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

fn service(pool: &SqlitePool) -> OpsService<SqliteOpsRepository, SqliteAuditRepository> {
    OpsService::new(
        SqliteOpsRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    )
}

async fn seed_base(pool: &SqlitePool) {
    sqlx::query(
        "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
         VALUES ('plat-1', 'douyin', '抖音', 'video', 'active')",
    )
    .execute(pool)
    .await
    .expect("seed platform");
    sqlx::query(
        "INSERT INTO creator_accounts (id, name, platform_id, status)
         VALUES ('acc-1', '我的账号', 'plat-1', 'active')",
    )
    .execute(pool)
    .await
    .expect("seed account");
    sqlx::query(
        "INSERT INTO content_projects
            (id, project_code, project_name, creator_account_id, platform_id, created_at, updated_at)
         VALUES ('proj-1', 'P-1', '发布测试项目', 'acc-1', 'plat-1', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .execute(pool)
    .await
    .expect("seed project");
    sqlx::query(
        "INSERT INTO performance_metrics (id, metric_code, metric_name, metric_category, unit, description)
         VALUES
            ('metric-play', 'play_count', '播放量', 'engagement', 'count', '视频播放次数'),
            ('metric-comment', 'comment_count', '评论数', 'engagement', 'count', '评论条数'),
            ('metric-repost', 'repost_count', '转发数', 'engagement', 'count', '转发次数')",
    )
    .execute(pool)
    .await
    .expect("seed metrics");
}

#[tokio::test]
async fn ops_tables_migrated() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "performance_metrics",
        "publish_records",
        "publish_snapshots",
        "performance_observations",
        "analytics_reports",
        "analytics_report_versions",
    ] {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?")
                .bind(table)
                .fetch_optional(&pool)
                .await
                .expect("query sqlite_master");
        assert!(row.is_some(), "表 {table} 未迁移");
    }

    cleanup(&path);
}

#[tokio::test]
async fn create_record_validates_account_platform_belonging() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_base(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let record = svc
        .create_record(
            CreatePublishRecordInput {
                project_id: "proj-1".to_owned(),
                platform_id: "plat-1".to_owned(),
                creator_account_id: "acc-1".to_owned(),
                title: "首条视频".to_owned(),
                caption: None,
                cover_asset_id: None,
                published_at: None,
                platform_content_id: None,
                content_url: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create publish record");

    assert_eq!(record.status.as_str(), "draft");
    assert_eq!(record.project_id, "proj-1");

    // 账号不属于所选平台：必须 VALIDATION_FAILED，不写入记录。
    let result = svc
        .create_record(
            CreatePublishRecordInput {
                project_id: "proj-1".to_owned(),
                platform_id: "plat-1".to_owned(),
                creator_account_id: "acc-unknown".to_owned(),
                title: "归属校验失败".to_owned(),
                caption: None,
                cover_asset_id: None,
                published_at: None,
                platform_content_id: None,
                content_url: None,
                status: None,
            },
            &trace,
        )
        .await;
    let err: AppError = result.expect_err("账号归属不符应被拒绝");
    assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    let records = svc
        .list_records(Some("proj-1"), &trace)
        .await
        .expect("list records");
    assert_eq!(records.len(), 1, "归属校验失败不得落库");

    cleanup(&path);
}

#[tokio::test]
async fn observations_append_only_and_preserve_original_on_idempotent_repeat() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_base(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let record = svc
        .create_record(
            CreatePublishRecordInput {
                project_id: "proj-1".to_owned(),
                platform_id: "plat-1".to_owned(),
                creator_account_id: "acc-1".to_owned(),
                title: "观测追加测试".to_owned(),
                caption: None,
                cover_asset_id: None,
                published_at: None,
                platform_content_id: None,
                content_url: None,
                status: Some("published".to_owned()),
            },
            &trace,
        )
        .await
        .expect("create record");

    let snapshot = svc
        .create_snapshot(
            CreateSnapshotInput {
                publish_record_id: record.id.clone(),
                collected_at: "2027-01-02T10:00:00Z".to_owned(),
                observation_window: Some("7d".to_owned()),
                collection_source: Some("platform_import".to_owned()),
                source_reference: Some("export-2027-01-02".to_owned()),
                status: None,
            },
            &trace,
        )
        .await
        .expect("create snapshot");

    let first = svc
        .create_observation(
            CreateObservationInput {
                snapshot_id: snapshot.id.clone(),
                metric_code: "play_count".to_owned(),
                metric_value: Some(1200.0),
                metric_value_text: None,
                source_type: "platform_import".to_owned(),
                confidence_note: None,
            },
            &trace,
        )
        .await
        .expect("create observation");
    assert_eq!(first.metric_value, Some(1200.0));
    assert!(first.metric_value_text.is_none());

    // 非数值型观测：以文本承载，数值为 NULL，不填 0、不伪造。
    let text_only = svc
        .create_observation(
            CreateObservationInput {
                snapshot_id: snapshot.id.clone(),
                metric_code: "repost_count".to_owned(),
                metric_value: None,
                metric_value_text: Some("平台原文：暂无转发数据".to_owned()),
                source_type: "manual_entry".to_owned(),
                confidence_note: Some("口径待补".to_owned()),
            },
            &trace,
        )
        .await
        .expect("create text observation");
    assert!(text_only.metric_value.is_none());
    assert_eq!(
        text_only.metric_value_text.as_deref(),
        Some("平台原文：暂无转发数据")
    );

    // 同一快照 + 指标重复导入：保留原始观测，不覆盖、不新增第二条。
    let repeated = svc
        .create_observation(
            CreateObservationInput {
                snapshot_id: snapshot.id.clone(),
                metric_code: "play_count".to_owned(),
                metric_value: Some(9999.0),
                metric_value_text: Some("不应覆盖原始值".to_owned()),
                source_type: "platform_import".to_owned(),
                confidence_note: None,
            },
            &trace,
        )
        .await
        .expect("repeat observation");
    assert_eq!(repeated.id, first.id);
    assert_eq!(repeated.metric_value, Some(1200.0), "原始数值不得被覆盖");
    assert!(repeated.metric_value_text.is_none(), "原始文本不得被覆盖");

    let observations = svc
        .list_observations(&snapshot.id, &trace)
        .await
        .expect("list observations");
    assert_eq!(observations.len(), 2, "重复导入不得新增观测");

    // 数值与原始文本同时为空：拒绝。
    let invalid = svc
        .create_observation(
            CreateObservationInput {
                snapshot_id: snapshot.id.clone(),
                metric_code: "comment_count".to_owned(),
                metric_value: None,
                metric_value_text: None,
                source_type: "manual_entry".to_owned(),
                confidence_note: None,
            },
            &trace,
        )
        .await;
    let err: AppError = invalid.expect_err("数值与文本同时为空应被拒绝");
    assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    cleanup(&path);
}

#[tokio::test]
async fn preview_reports_bad_rows_and_commit_is_idempotent() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_base(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let record = svc
        .create_record(
            CreatePublishRecordInput {
                project_id: "proj-1".to_owned(),
                platform_id: "plat-1".to_owned(),
                creator_account_id: "acc-1".to_owned(),
                title: "导入预演测试".to_owned(),
                caption: None,
                cover_asset_id: None,
                published_at: None,
                platform_content_id: None,
                content_url: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create record");
    let snapshot = svc
        .create_snapshot(
            CreateSnapshotInput {
                publish_record_id: record.id.clone(),
                collected_at: "2027-01-02T11:00:00Z".to_owned(),
                observation_window: None,
                collection_source: None,
                source_reference: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create snapshot");

    // 预演：两行通过、一行指标未定义（错误行报告），不落库。
    let preview = svc
        .preview_observations(
            vec![
                PreviewObservationRow {
                    metric_code: "play_count".to_owned(),
                    metric_value: Some(1000.0),
                    metric_value_text: None,
                    source_type: "platform_import".to_owned(),
                    confidence_note: None,
                },
                PreviewObservationRow {
                    metric_code: "comment_count".to_owned(),
                    metric_value: None,
                    metric_value_text: Some("32 条评论".to_owned()),
                    source_type: "manual_entry".to_owned(),
                    confidence_note: None,
                },
                PreviewObservationRow {
                    metric_code: "unknown_metric".to_owned(),
                    metric_value: Some(1.0),
                    metric_value_text: None,
                    source_type: "system_computed".to_owned(),
                    confidence_note: None,
                },
            ],
            &trace,
        )
        .await
        .expect("preview observations");

    assert_eq!(preview.valid_rows.len(), 2);
    assert_eq!(preview.errors.len(), 1);
    assert_eq!(preview.errors[0].field, "metric_code");

    // 预演不落库：提交前观测为空。
    let before = svc
        .list_observations(&snapshot.id, &trace)
        .await
        .expect("list observations before commit");
    assert!(before.is_empty(), "预演不得落库");

    let valid_rows = preview.valid_rows;
    let committed = svc
        .commit_observations(&snapshot.id, valid_rows.clone(), &trace)
        .await
        .expect("commit preview rows");
    assert_eq!(committed.len(), 2);

    // 重复提交：幂等，保留原始观测。
    let committed_again = svc
        .commit_observations(&snapshot.id, valid_rows, &trace)
        .await
        .expect("repeat commit");
    assert_eq!(committed_again.len(), 2);
    for (first, again) in committed.iter().zip(committed_again.iter()) {
        assert_eq!(first.id, again.id);
    }

    let observations = svc
        .list_observations(&snapshot.id, &trace)
        .await
        .expect("list observations");
    assert_eq!(observations.len(), 2, "重复提交不得新增观测");

    cleanup(&path);
}

#[tokio::test]
async fn report_created_with_first_version_number_one() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_base(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let detail = svc
        .create_report(
            CreateReportInput {
                report_name: "周报 2027-W1".to_owned(),
                creator_account_id: Some("acc-1".to_owned()),
                platform_id: Some("plat-1".to_owned()),
                period_start: Some("2026-12-26".to_owned()),
                period_end: Some("2027-01-01".to_owned()),
                report_type: Some("weekly".to_owned()),
                report_content: Some(r#"{"summary": "首版汇总"}"#.to_owned()),
            },
            &trace,
        )
        .await
        .expect("create report");

    assert_eq!(detail.report.report_name, "周报 2027-W1");
    assert_eq!(detail.versions.len(), 1);
    assert_eq!(detail.versions[0].version_number, 1);

    let fetched = svc
        .get_report(&detail.report.id, &trace)
        .await
        .expect("get report detail");
    assert_eq!(fetched.versions.len(), 1);
    assert_eq!(fetched.versions[0].version_number, 1);

    let reports = svc
        .list_reports(Some("acc-1"), &trace)
        .await
        .expect("list reports");
    assert_eq!(reports.len(), 1);

    cleanup(&path);
}

#[tokio::test]
async fn summary_counts_reflect_real_records() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_base(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let empty = svc
        .get_summary(Some("proj-1"), &trace)
        .await
        .expect("summary");
    assert_eq!(empty.record_count, 0);
    assert_eq!(empty.snapshot_count, 0);
    assert_eq!(empty.observation_count, 0);
    assert!(empty.latest_collected_at.is_none());

    let record = svc
        .create_record(
            CreatePublishRecordInput {
                project_id: "proj-1".to_owned(),
                platform_id: "plat-1".to_owned(),
                creator_account_id: "acc-1".to_owned(),
                title: "汇总计数测试".to_owned(),
                caption: None,
                cover_asset_id: None,
                published_at: None,
                platform_content_id: None,
                content_url: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create record");
    let snapshot = svc
        .create_snapshot(
            CreateSnapshotInput {
                publish_record_id: record.id.clone(),
                collected_at: "2027-01-02T12:00:00Z".to_owned(),
                observation_window: None,
                collection_source: None,
                source_reference: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create snapshot");
    svc.create_observation(
        CreateObservationInput {
            snapshot_id: snapshot.id.clone(),
            metric_code: "play_count".to_owned(),
            metric_value: Some(500.0),
            metric_value_text: None,
            source_type: "system_computed".to_owned(),
            confidence_note: None,
        },
        &trace,
    )
    .await
    .expect("create observation");

    let summary = svc
        .get_summary(Some("proj-1"), &trace)
        .await
        .expect("summary");
    assert_eq!(summary.record_count, 1);
    assert_eq!(summary.snapshot_count, 1);
    assert_eq!(summary.observation_count, 1);
    assert_eq!(
        summary.latest_collected_at.as_deref(),
        Some("2027-01-02T12:00:00Z")
    );

    cleanup(&path);
}
