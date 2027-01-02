//! W6-02 预测域仓储 / 服务集成测试（真实 SQLite 空库 + 迁移 + 服务装配）。
//!
//! 覆盖卡面 §6 验收：数据不足状态、无校准不输出概率 / 置信度、actual=0 相对误差 NULL、
//! 误差计算与区间覆盖、数据截止时间防泄漏窗口、预测记录不被覆盖、模型版本不可变。

use std::path::PathBuf;

use application::{
    CreatePredictionRunInput, CreatePredictionVersionInput, ExecutePredictionInput,
    ExecuteResultInput, PredictionService, RecalculateErrorInput, SnapshotInput,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::prediction::{SqlitePredictionModelRepository, SqlitePredictionRunRepository};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w6-02-{}.db", Uuid::new_v4()));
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

fn service(
    pool: &SqlitePool,
) -> PredictionService<
    SqlitePredictionModelRepository,
    SqlitePredictionRunRepository,
    SqliteAuditRepository,
> {
    PredictionService::new(
        SqlitePredictionModelRepository::new(pool.clone()),
        SqlitePredictionRunRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    )
}

async fn seed_project(pool: &SqlitePool) {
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
         VALUES ('proj-1', 'P-1', '预测测试项目', 'acc-1', 'plat-1', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .execute(pool)
    .await
    .expect("seed project");
}

/// W6-03 FK 衔接：`prediction_errors.actual_observation_id` 现引用 `performance_observations(id)`
/// （docs/04 §5.9）。误差夹具需先落一条真实观测及其上游指标 / 记录 / 快照，满足外键存在性校验。
async fn seed_error_observation(pool: &SqlitePool, observation_id: &str, metric_code: &str) {
    let metric_id = format!("metric-{observation_id}");
    sqlx::query(
        "INSERT INTO performance_metrics
            (id, metric_code, metric_name, metric_category, unit, description)
         VALUES (?, ?, ?, 'engagement', 'count', '预测误差 FK 夹具')",
    )
    .bind(&metric_id)
    .bind(metric_code)
    .bind(metric_code)
    .execute(pool)
    .await
    .expect("seed metric for error observation");
    sqlx::query(
        "INSERT INTO publish_records
            (id, project_id, platform_id, creator_account_id, title, publish_status, created_at, updated_at)
         VALUES ('record-err', 'proj-1', 'plat-1', 'acc-1', '预测误差夹具', 'published',
             CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .execute(pool)
    .await
    .expect("seed record for error observation");
    sqlx::query(
        "INSERT INTO publish_snapshots
            (id, publish_record_id, collected_at, collection_status, created_at)
         VALUES ('snapshot-err', 'record-err', CURRENT_TIMESTAMP, 'collected', CURRENT_TIMESTAMP)",
    )
    .execute(pool)
    .await
    .expect("seed snapshot for error observation");
    sqlx::query(
        "INSERT INTO performance_observations
            (id, publish_snapshot_id, metric_id, metric_value, source_type, created_at)
         VALUES (?, 'snapshot-err', ?, NULL, 'system_computed', CURRENT_TIMESTAMP)",
    )
    .bind(observation_id)
    .bind(&metric_id)
    .execute(pool)
    .await
    .expect("seed error observation");
}

#[tokio::test]
async fn prediction_tables_migrated() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "prediction_models",
        "prediction_model_versions",
        "prediction_features",
        "prediction_runs",
        "prediction_results",
        "prediction_feature_snapshots",
        "prediction_errors",
        "model_calibrations",
        "platform_baselines",
        "audience_segments",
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

async fn seed_enabled_model(
    svc: &PredictionService<
        SqlitePredictionModelRepository,
        SqlitePredictionRunRepository,
        SqliteAuditRepository,
    >,
    trace: &TraceId,
) -> String {
    let model = svc
        .create_model(
            application::CreatePredictionModelInput {
                model_code: "video-predict".to_owned(),
                model_name: "成片播放预测模型".to_owned(),
                platform_id: Some("plat-1".to_owned()),
                model_type: "content_performance".to_owned(),
                description: None,
            },
            trace,
        )
        .await
        .expect("create prediction model");
    let version = svc
        .create_version(
            CreatePredictionVersionInput {
                prediction_model_id: model.id.clone(),
                algorithm_type: "baseline_average".to_owned(),
                feature_schema_version: "schema-1".to_owned(),
                model_parameters_json: None,
                training_data_period: None,
                validation_method: None,
                created_by: None,
            },
            trace,
        )
        .await
        .expect("create prediction version");
    svc.enable_version(&version.id, trace)
        .await
        .expect("enable prediction version");
    version.id
}

#[tokio::test]
async fn execute_completed_run_persists_null_probability_without_calibration() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let version_id = seed_enabled_model(&svc, &trace).await;

    let run = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version_id,
                target_type: "video".to_owned(),
                target_id: "video-1".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-02T10:00:00Z".to_owned(),
                prediction_horizon: Some("7d".to_owned()),
                platform_id: Some("plat-1".to_owned()),
                data_cutoff_at: "2027-01-02T09:00:00Z".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create prediction run");

    let detail = svc
        .execute_run(
            ExecutePredictionInput {
                run_id: run.id.clone(),
                status: "completed".to_owned(),
                snapshot: SnapshotInput {
                    feature_schema_version: "schema-1".to_owned(),
                    feature_values_json: Some(r#"{"play_count": 1200}"#.to_owned()),
                    source_summary_json: Some(r#"{"source": "history"}"#.to_owned()),
                },
                results: vec![ExecuteResultInput {
                    metric_code: "play_count".to_owned(),
                    predicted_value: Some(1000.0),
                    lower_bound: Some(800.0),
                    upper_bound: Some(1200.0),
                    // 无校准依据：概率 / 置信度必须为 None，不填 0、不伪造。
                    confidence_level: None,
                    scenario_type: "base".to_owned(),
                    probability: None,
                    unit: Some("count".to_owned()),
                }],
            },
            &trace,
        )
        .await
        .expect("execute completed run");

    assert_eq!(detail.run.prediction_status.as_str(), "completed");
    let result = detail.results.first().expect("one result");
    assert!(result.probability.is_none(), "无校准概率必须为 NULL");
    assert!(result.confidence_level.is_none(), "无校准置信度必须为 NULL");
    assert!(detail.snapshot.is_some(), "必须落特征快照");

    cleanup(&path);
}

#[tokio::test]
async fn insufficient_data_run_is_kept_as_partial() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let version_id = seed_enabled_model(&svc, &trace).await;
    let run = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version_id,
                target_type: "video".to_owned(),
                target_id: "video-2".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-02T10:00:00Z".to_owned(),
                prediction_horizon: None,
                platform_id: Some("plat-1".to_owned()),
                data_cutoff_at: "2027-01-02T09:00:00Z".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create prediction run");

    let detail = svc
        .execute_run(
            ExecutePredictionInput {
                run_id: run.id.clone(),
                status: "insufficient_data".to_owned(),
                snapshot: SnapshotInput {
                    feature_schema_version: "schema-1".to_owned(),
                    feature_values_json: None,
                    source_summary_json: Some(r#"{"missing": ["fan_count"]}"#.to_owned()),
                },
                results: vec![ExecuteResultInput {
                    metric_code: "play_count".to_owned(),
                    predicted_value: Some(600.0),
                    lower_bound: None,
                    upper_bound: None,
                    confidence_level: None,
                    scenario_type: "base".to_owned(),
                    probability: None,
                    unit: None,
                }],
            },
            &trace,
        )
        .await
        .expect("execute insufficient-data run");

    assert_eq!(detail.run.prediction_status.as_str(), "insufficient_data");
    assert_eq!(detail.results.len(), 1);

    cleanup(&path);
}

#[tokio::test]
async fn relative_error_is_null_when_actual_is_zero() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let version_id = seed_enabled_model(&svc, &trace).await;
    let run = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version_id,
                target_type: "video".to_owned(),
                target_id: "video-3".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-02T10:00:00Z".to_owned(),
                prediction_horizon: None,
                platform_id: Some("plat-1".to_owned()),
                data_cutoff_at: "2027-01-02T09:00:00Z".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create prediction run");
    svc.execute_run(
        ExecutePredictionInput {
            run_id: run.id.clone(),
            status: "completed".to_owned(),
            snapshot: SnapshotInput {
                feature_schema_version: "schema-1".to_owned(),
                feature_values_json: None,
                source_summary_json: None,
            },
            results: vec![ExecuteResultInput {
                metric_code: "comment_count".to_owned(),
                predicted_value: Some(50.0),
                lower_bound: Some(20.0),
                upper_bound: Some(80.0),
                confidence_level: None,
                scenario_type: "base".to_owned(),
                probability: None,
                unit: None,
            }],
        },
        &trace,
    )
    .await
    .expect("execute run");
    seed_error_observation(&pool, "obs-1", "comment_count").await;

    // actual = 0：相对误差必须 NULL，绝对误差与区间覆盖仍按口径计算。
    let error = svc
        .recalculate_error(
            RecalculateErrorInput {
                run_id: run.id.clone(),
                metric_code: "comment_count".to_owned(),
                actual_observation_id: Some("obs-1".to_owned()),
                actual_value: 0.0,
            },
            &trace,
        )
        .await
        .expect("recalculate error with actual=0");

    assert_eq!(error.absolute_error, Some(-50.0));
    assert!(
        error.relative_error.is_none(),
        "actual=0 时相对误差必须为 NULL"
    );
    assert_eq!(error.interval_covered, Some(false));

    cleanup(&path);
}

#[tokio::test]
async fn error_computed_and_interval_covered_flag() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let version_id = seed_enabled_model(&svc, &trace).await;
    let run = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version_id,
                target_type: "video".to_owned(),
                target_id: "video-4".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-02T10:00:00Z".to_owned(),
                prediction_horizon: None,
                platform_id: Some("plat-1".to_owned()),
                data_cutoff_at: "2027-01-02T09:00:00Z".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create prediction run");
    svc.execute_run(
        ExecutePredictionInput {
            run_id: run.id.clone(),
            status: "completed".to_owned(),
            snapshot: SnapshotInput {
                feature_schema_version: "schema-1".to_owned(),
                feature_values_json: None,
                source_summary_json: None,
            },
            results: vec![ExecuteResultInput {
                metric_code: "play_count".to_owned(),
                predicted_value: Some(1000.0),
                lower_bound: Some(800.0),
                upper_bound: Some(1200.0),
                confidence_level: None,
                scenario_type: "base".to_owned(),
                probability: None,
                unit: None,
            }],
        },
        &trace,
    )
    .await
    .expect("execute run");
    seed_error_observation(&pool, "obs-2", "play_count").await;

    // actual 1200 落在 [800, 1200]：绝对误差 200，相对误差 0.2，区间覆盖 true。
    let error = svc
        .recalculate_error(
            RecalculateErrorInput {
                run_id: run.id.clone(),
                metric_code: "play_count".to_owned(),
                actual_observation_id: Some("obs-2".to_owned()),
                actual_value: 1200.0,
            },
            &trace,
        )
        .await
        .expect("recalculate error");

    assert_eq!(error.absolute_error, Some(200.0));
    let relative_error = error.relative_error.expect("actual 非零时必须有相对误差");
    assert!((relative_error - 1.0 / 6.0).abs() < 1e-9);
    assert_eq!(error.interval_covered, Some(true));

    cleanup(&path);
}

#[tokio::test]
async fn cutoff_after_prediction_time_is_rejected() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let version_id = seed_enabled_model(&svc, &trace).await;

    // 数据截止时间晚于预测时间：违反防未来数据泄漏口径，必须拒绝。
    let result = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version_id,
                target_type: "video".to_owned(),
                target_id: "video-5".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-02T09:00:00Z".to_owned(),
                prediction_horizon: None,
                platform_id: Some("plat-1".to_owned()),
                data_cutoff_at: "2027-01-02T10:00:00Z".to_owned(),
            },
            &trace,
        )
        .await;

    let err: AppError = result.expect_err("截止时间晚于预测时间应被拒绝");
    assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    cleanup(&path);
}

#[tokio::test]
async fn non_enabled_version_cannot_create_run() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let model = svc
        .create_model(
            application::CreatePredictionModelInput {
                model_code: "draft-predict".to_owned(),
                model_name: "草稿预测模型".to_owned(),
                platform_id: None,
                model_type: "content_performance".to_owned(),
                description: None,
            },
            &trace,
        )
        .await
        .expect("create model");
    let version = svc
        .create_version(
            CreatePredictionVersionInput {
                prediction_model_id: model.id.clone(),
                algorithm_type: "other".to_owned(),
                feature_schema_version: "schema-1".to_owned(),
                model_parameters_json: None,
                training_data_period: None,
                validation_method: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create draft version");

    let result = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version.id.clone(),
                target_type: "video".to_owned(),
                target_id: "video-6".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-02T10:00:00Z".to_owned(),
                prediction_horizon: None,
                platform_id: None,
                data_cutoff_at: "2027-01-02T09:00:00Z".to_owned(),
            },
            &trace,
        )
        .await;

    let err: AppError = result.expect_err("草稿版本不能发起预测");
    assert_eq!(err.code.as_str(), ErrorCode::INVALID_STATE.code);

    cleanup(&path);
}

#[tokio::test]
async fn second_run_does_not_overwrite_first() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let version_id = seed_enabled_model(&svc, &trace).await;

    let first = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version_id.clone(),
                target_type: "video".to_owned(),
                target_id: "video-7".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-01T10:00:00Z".to_owned(),
                prediction_horizon: None,
                platform_id: Some("plat-1".to_owned()),
                data_cutoff_at: "2027-01-01T09:00:00Z".to_owned(),
            },
            &trace,
        )
        .await
        .expect("first run");
    let second = svc
        .create_run(
            CreatePredictionRunInput {
                project_id: "proj-1".to_owned(),
                prediction_model_version_id: version_id,
                target_type: "video".to_owned(),
                target_id: "video-7".to_owned(),
                target_version_id: None,
                prediction_time: "2027-01-02T10:00:00Z".to_owned(),
                prediction_horizon: None,
                platform_id: Some("plat-1".to_owned()),
                data_cutoff_at: "2027-01-02T09:00:00Z".to_owned(),
            },
            &trace,
        )
        .await
        .expect("second run");

    assert_ne!(first.id, second.id);
    let runs = svc
        .list_runs("proj-1", Some("video"), Some("video-7"), &trace)
        .await
        .expect("list runs");
    assert_eq!(runs.len(), 2, "同一内容两次预测都必须保留");

    cleanup(&path);
}
