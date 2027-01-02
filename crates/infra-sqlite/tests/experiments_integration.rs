//! W6-04 创作实验域仓储 / 服务集成测试（真实 SQLite 空库 + 迁移 + 服务装配）。
//!
//! 覆盖卡面 §6 验收：实验创建 / 分组 / 指标 / 结果汇总；边界与错误：类型 / 状态 / 归属校验、
//! UNIQUE(experiment_id, project_id) 冲突、结论须带局限、未知实验 NOT_FOUND。

use std::path::PathBuf;

use application::{
    AddMetricInput, AddProjectInput, CreateExperimentRequest, CreateResultInput,
    CreateVariantInput, ExperimentService, UpdateExperimentInput,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::experiments::SqliteExperimentRepository;
use infra_sqlite::migrations::MigrationRunner;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w6-04-{}.db", Uuid::new_v4()));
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
) -> ExperimentService<SqliteExperimentRepository, SqliteAuditRepository> {
    ExperimentService::new(
        SqliteExperimentRepository::new(pool.clone()),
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
         VALUES ('proj-1', 'P-1', '实验项目', 'acc-1', 'plat-1', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .execute(pool)
    .await
    .expect("seed project");
}

#[tokio::test]
async fn experiments_tables_migrated() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "experiments",
        "experiment_variants",
        "experiment_projects",
        "experiment_metrics",
        "experiment_results",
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
async fn create_experiment_with_variants_and_metrics_loads_detail() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let detail = svc
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: "封面图 A/B 测试".to_owned(),
                objective: Some("比较两种封面对点击率的影响".to_owned()),
                hypothesis: Some("信息型封面点击率更高".to_owned()),
                experiment_type: "randomized_experiment".to_owned(),
                status: None,
                start_at: Some("2027-01-02T10:00:00Z".to_owned()),
                end_at: None,
                variants: vec![
                    CreateVariantInput {
                        variant_name: "control".to_owned(),
                        variant_type: "control".to_owned(),
                        variable_configuration_json: Some(r#"{"cover":"A"}"#.to_owned()),
                    },
                    CreateVariantInput {
                        variant_name: "treatment".to_owned(),
                        variant_type: "treatment".to_owned(),
                        variable_configuration_json: Some(r#"{"cover":"B"}"#.to_owned()),
                    },
                ],
                metrics: vec![
                    AddMetricInput {
                        metric_code: "click_rate".to_owned(),
                        evaluation_method: Some("两样本比例检验".to_owned()),
                    },
                    AddMetricInput {
                        metric_code: "view_duration".to_owned(),
                        evaluation_method: None,
                    },
                ],
            },
            &trace,
        )
        .await
        .expect("create experiment");

    assert_eq!(detail.experiment.experiment_name, "封面图 A/B 测试");
    assert_eq!(detail.experiment.status.as_str(), "draft");
    assert_eq!(detail.variants.len(), 2);
    assert_eq!(detail.metrics.len(), 2);
    assert!(detail.projects.is_empty());

    let loaded = svc
        .get_experiment(&detail.experiment.id, &trace)
        .await
        .expect("get experiment");
    assert_eq!(loaded.experiment.id, detail.experiment.id);
    assert_eq!(loaded.variants.len(), 2);
    assert_eq!(loaded.metrics.len(), 2);

    cleanup(&path);
}

#[tokio::test]
async fn list_experiments_filters_by_status() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let first = svc
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: "进行中实验".to_owned(),
                objective: None,
                hypothesis: None,
                experiment_type: "quasi_experiment".to_owned(),
                status: Some("running".to_owned()),
                start_at: None,
                end_at: None,
                variants: Vec::new(),
                metrics: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("create running experiment");
    let _ = first;
    svc.create_experiment(
        CreateExperimentRequest {
            experiment_name: "草稿实验".to_owned(),
            objective: None,
            hypothesis: None,
            experiment_type: "observational_comparison".to_owned(),
            status: None,
            start_at: None,
            end_at: None,
            variants: Vec::new(),
            metrics: Vec::new(),
        },
        &trace,
    )
    .await
    .expect("create draft experiment");

    let running = svc
        .list_experiments(Some("running"), &trace)
        .await
        .expect("list running");
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].experiment_name, "进行中实验");

    let all = svc.list_experiments(None, &trace).await.expect("list all");
    assert_eq!(all.len(), 2);

    cleanup(&path);
}

#[tokio::test]
async fn update_experiment_changes_status_and_fields() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let created = svc
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: "待更新实验".to_owned(),
                objective: None,
                hypothesis: None,
                experiment_type: "quasi_experiment".to_owned(),
                status: None,
                start_at: None,
                end_at: None,
                variants: Vec::new(),
                metrics: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("create experiment");

    let updated = svc
        .update_experiment(
            &created.experiment.id,
            UpdateExperimentInput {
                experiment_name: Some("更新后的名称".to_owned()),
                objective: None,
                hypothesis: Some("更新后的假设".to_owned()),
                status: Some("completed".to_owned()),
                start_at: None,
                end_at: Some("2027-01-03T10:00:00Z".to_owned()),
            },
            &trace,
        )
        .await
        .expect("update experiment");

    assert_eq!(updated.experiment_name, "更新后的名称");
    assert_eq!(updated.status.as_str(), "completed");
    assert_eq!(updated.hypothesis.as_deref(), Some("更新后的假设"));

    cleanup(&path);
}

#[tokio::test]
async fn add_project_rejects_duplicate_experiment_project() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let created = svc
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: "项目挂接实验".to_owned(),
                objective: None,
                hypothesis: None,
                experiment_type: "observational_comparison".to_owned(),
                status: None,
                start_at: None,
                end_at: None,
                variants: Vec::new(),
                metrics: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("create experiment");

    svc.add_project(
        &created.experiment.id,
        AddProjectInput {
            variant_id: None,
            project_id: "proj-1".to_owned(),
        },
        &trace,
    )
    .await
    .expect("first project added");

    let duplicate = svc
        .add_project(
            &created.experiment.id,
            AddProjectInput {
                variant_id: None,
                project_id: "proj-1".to_owned(),
            },
            &trace,
        )
        .await;
    let err: AppError = duplicate.expect_err("重复挂接项目应被拒绝");
    // UNIQUE 冲突映射为 CONFLICT。
    assert_eq!(err.code.as_str(), ErrorCode::CONFLICT.code);

    cleanup(&path);
}

#[tokio::test]
async fn result_requires_limitations_when_conclusion_given() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let created = svc
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: "结果记录实验".to_owned(),
                objective: None,
                hypothesis: None,
                experiment_type: "randomized_experiment".to_owned(),
                status: None,
                start_at: None,
                end_at: None,
                variants: Vec::new(),
                metrics: Vec::new(),
            },
            &trace,
        )
        .await
        .expect("create experiment");

    // 给出结论但缺局限：VALIDATION_FAILED，不落库。
    let missing_limit = svc
        .create_result(
            CreateResultInput {
                experiment_id: created.experiment.id.clone(),
                result_summary: Some("两组差异有限".to_owned()),
                statistical_result_json: None,
                limitations: None,
                conclusion: Some("信息型封面更优".to_owned()),
            },
            &trace,
        )
        .await;
    let err: AppError = missing_limit.expect_err("缺局限的结论应被拒绝");
    assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    // 带局限的结果可以落库；统计结果缺失以 NULL 承载，不伪造。
    let result = svc
        .create_result(
            CreateResultInput {
                experiment_id: created.experiment.id.clone(),
                result_summary: Some("两组差异有限，样本量较小".to_owned()),
                statistical_result_json: None,
                limitations: Some("样本仅来自单平台两周流量，不作因果外推".to_owned()),
                conclusion: Some("观察性差异，支持后续扩大样本验证".to_owned()),
            },
            &trace,
        )
        .await
        .expect("create result");
    assert!(result.statistical_result_json.is_none());
    assert!(result.limitations.is_some());

    cleanup(&path);
}

#[tokio::test]
async fn unknown_experiment_is_not_found() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let missing = svc.get_experiment("exp-missing", &trace).await;
    let err: AppError = missing.expect_err("未知实验应 NOT_FOUND");
    assert_eq!(err.code.as_str(), ErrorCode::NOT_FOUND.code);

    let missing_result = svc
        .create_result(
            CreateResultInput {
                experiment_id: "exp-missing".to_owned(),
                result_summary: None,
                statistical_result_json: None,
                limitations: Some("局限".to_owned()),
                conclusion: None,
            },
            &trace,
        )
        .await;
    let err: AppError = missing_result.expect_err("未知实验结果应 NOT_FOUND");
    assert_eq!(err.code.as_str(), ErrorCode::NOT_FOUND.code);

    cleanup(&path);
}

#[tokio::test]
async fn invalid_type_and_empty_name_are_rejected() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let bad_type = svc
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: "类型非法实验".to_owned(),
                objective: None,
                hypothesis: None,
                experiment_type: "bogus".to_owned(),
                status: None,
                start_at: None,
                end_at: None,
                variants: Vec::new(),
                metrics: Vec::new(),
            },
            &trace,
        )
        .await;
    let err: AppError = bad_type.expect_err("非法类型应被拒绝");
    assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    let empty_name = svc
        .create_experiment(
            CreateExperimentRequest {
                experiment_name: "   ".to_owned(),
                objective: None,
                hypothesis: None,
                experiment_type: "quasi_experiment".to_owned(),
                status: None,
                start_at: None,
                end_at: None,
                variants: Vec::new(),
                metrics: Vec::new(),
            },
            &trace,
        )
        .await;
    let err: AppError = empty_name.expect_err("空名称应被拒绝");
    assert_eq!(err.code.as_str(), ErrorCode::VALIDATION_FAILED.code);

    cleanup(&path);
}
