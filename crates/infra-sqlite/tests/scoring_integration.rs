//! W6-01 评分域仓储 / 服务集成测试（真实 SQLite 空库 + 迁移 + 服务装配）。
//!
//! 覆盖卡面 §5 验收：权重和校验（1e-9 容差）、缺失维度总分 NULL、人工调整生成新 run
//! 不覆盖旧 run、模型版本不可变、完整评分链路与比较。

use std::path::PathBuf;

use application::{
    CreateModelVersionInput, CreateScoringModelInput, CreateScoringRunInput, ExecuteItemInput,
    ExecuteScoringRunInput, ScoringService, VersionDimensionInput,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::scoring::{SqliteScoringModelRepository, SqliteScoringRunRepository};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

fn temp_db_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w6-01-{}.db", Uuid::new_v4()));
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

fn service(pool: &SqlitePool) -> ScoringService<
    SqliteScoringModelRepository,
    SqliteScoringRunRepository,
    SqliteAuditRepository,
> {
    ScoringService::new(
        SqliteScoringModelRepository::new(pool.clone()),
        SqliteScoringRunRepository::new(pool.clone()),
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
         VALUES ('proj-1', 'P-1', '评分测试项目', 'acc-1', 'plat-1', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
    )
    .execute(pool)
    .await
    .expect("seed project");
}

fn dimensions_payload(weights: &[(f64, &str)]) -> Vec<VersionDimensionInput> {
    weights
        .iter()
        .enumerate()
        .map(|(order, (weight, code))| VersionDimensionInput {
            dimension_code: (*code).to_owned(),
            dimension_name: format!("维度 {code}"),
            weight: *weight,
            scoring_method: "rubric_manual".to_owned(),
            evaluation_rules_json: Some("评分标准文本".to_owned()),
            sort_order: i32::try_from(order).unwrap_or(0),
        })
        .collect()
}

#[tokio::test]
async fn scoring_tables_migrated() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;

    for table in [
        "scoring_models",
        "scoring_model_versions",
        "scoring_dimensions",
        "scoring_model_dimensions",
        "scoring_runs",
        "scoring_items",
        "scoring_evidence_links",
        "scoring_model_experiments",
    ] {
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?",
        )
        .bind(table)
        .fetch_optional(&pool)
        .await
        .expect("query sqlite_master");
        assert!(row.is_some(), "表 {table} 未迁移");
    }

    cleanup(&path);
}

#[tokio::test]
async fn weight_sum_mismatch_is_rejected() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let model = svc
        .create_model(
            CreateScoringModelInput {
                model_code: "topic-score".to_owned(),
                model_name: "选题评分模型".to_owned(),
                model_category: "topic".to_owned(),
                description: None,
                applicable_scope: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create model");

    // 0.5 + 0.4 = 0.9，权重和不等于 1，必须拒绝。
    let result = svc
        .create_version(
            CreateModelVersionInput {
                scoring_model_id: model.id.clone(),
                dimensions: dimensions_payload(&[(0.5, "hook"), (0.4, "value")]),
                created_by: None,
            },
            &trace,
        )
        .await;

    let err: AppError = result.expect_err("权重和不等于 1 应被拒绝");
    assert_eq!(err.code, ErrorCode::VALIDATION_FAILED);
    cleanup(&path);
}

#[tokio::test]
async fn missing_dimension_total_score_is_null() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let model = svc
        .create_model(
            CreateScoringModelInput {
                model_code: "video-score".to_owned(),
                model_name: "成片评分模型".to_owned(),
                model_category: "video".to_owned(),
                description: None,
                applicable_scope: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create model");
    let version = svc
        .create_version(
            CreateModelVersionInput {
                scoring_model_id: model.id.clone(),
                dimensions: dimensions_payload(&[
                    (0.5, "hook"),
                    (0.3, "value"),
                    (0.2, "finish"),
                ]),
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create version");
    svc.enable_version(&version.id, &trace)
        .await
        .expect("enable version");

    let run = svc
        .create_run(
            CreateScoringRunInput {
                project_id: "proj-1".to_owned(),
                target_type: "video".to_owned(),
                target_id: "video-1".to_owned(),
                target_version_id: None,
                model_version_id: version.id.clone(),
                scoring_method: "ai_assisted".to_owned(),
                scored_by: None,
                source_run_id: None,
            },
            &trace,
        )
        .await
        .expect("create run");

    // 只打前两个维度，`finish` 缺失。
    let detail = svc
        .execute_run(
            ExecuteScoringRunInput {
                run_id: run.id.clone(),
                items: vec![
                    ExecuteItemInput {
                        dimension_code: "hook".to_owned(),
                        score: 80.0,
                        explanation: Some("开头有悬念".to_owned()),
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                    ExecuteItemInput {
                        dimension_code: "value".to_owned(),
                        score: 90.0,
                        explanation: Some("信息密度高".to_owned()),
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                ],
            },
            &trace,
        )
        .await
        .expect("execute partial run");

    assert_eq!(detail.run.evaluation_status.as_str(), "partial");
    assert!(detail.run.total_score.is_none(), "缺失维度时总分必须为 NULL");
    assert_eq!(detail.items.len(), 2);

    cleanup(&path);
}

#[tokio::test]
async fn manual_adjustment_keeps_original_run() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let model = svc
        .create_model(
            CreateScoringModelInput {
                model_code: "script-score".to_owned(),
                model_name: "文案评分模型".to_owned(),
                model_category: "script".to_owned(),
                description: None,
                applicable_scope: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create model");
    let version = svc
        .create_version(
            CreateModelVersionInput {
                scoring_model_id: model.id.clone(),
                dimensions: dimensions_payload(&[(0.5, "hook"), (0.5, "value")]),
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create version");
    svc.enable_version(&version.id, &trace)
        .await
        .expect("enable version");

    let first = svc
        .create_run(
            CreateScoringRunInput {
                project_id: "proj-1".to_owned(),
                target_type: "script".to_owned(),
                target_id: "script-1".to_owned(),
                target_version_id: None,
                model_version_id: version.id.clone(),
                scoring_method: "ai_assisted".to_owned(),
                scored_by: None,
                source_run_id: None,
            },
            &trace,
        )
        .await
        .expect("create first run");
    let first_detail = svc
        .execute_run(
            ExecuteScoringRunInput {
                run_id: first.id.clone(),
                items: vec![
                    ExecuteItemInput {
                        dimension_code: "hook".to_owned(),
                        score: 80.0,
                        explanation: None,
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                    ExecuteItemInput {
                        dimension_code: "value".to_owned(),
                        score: 60.0,
                        explanation: None,
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                ],
            },
            &trace,
        )
        .await
        .expect("execute first run");
    let first_total = first_detail.run.total_score;
    assert_eq!(first_total, Some(70.0));

    // 人工调整：基于同一模型版本创建新 run，不覆盖旧 run。
    let second = svc
        .create_run(
            CreateScoringRunInput {
                project_id: "proj-1".to_owned(),
                target_type: "script".to_owned(),
                target_id: "script-1".to_owned(),
                target_version_id: None,
                model_version_id: version.id.clone(),
                scoring_method: "rubric_manual".to_owned(),
                scored_by: Some("用户-1".to_owned()),
                source_run_id: Some(first.id.clone()),
            },
            &trace,
        )
        .await
        .expect("create adjusted run");
    assert_eq!(second.source_run_id, Some(first.id.clone()));

    let second_detail = svc
        .execute_run(
            ExecuteScoringRunInput {
                run_id: second.id.clone(),
                items: vec![
                    ExecuteItemInput {
                        dimension_code: "hook".to_owned(),
                        score: 100.0,
                        explanation: Some("人工上调".to_owned()),
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                    ExecuteItemInput {
                        dimension_code: "value".to_owned(),
                        score: 80.0,
                        explanation: None,
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                ],
            },
            &trace,
        )
        .await
        .expect("execute adjusted run");

    // 原 run 结果保留。
    let original = svc.get_run(&first.id, &trace).await.expect("get original run");
    assert_eq!(original.run.total_score, first_total);
    assert_eq!(original.run.evaluation_status.as_str(), "completed");
    assert_eq!(second_detail.run.total_score, Some(90.0));

    cleanup(&path);
}

#[tokio::test]
async fn released_version_dimensions_are_immutable() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let model = svc
        .create_model(
            CreateScoringModelInput {
                model_code: "storyboard-score".to_owned(),
                model_name: "分镜评分模型".to_owned(),
                model_category: "storyboard".to_owned(),
                description: None,
                applicable_scope: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create model");
    let v1 = svc
        .create_version(
            CreateModelVersionInput {
                scoring_model_id: model.id.clone(),
                dimensions: dimensions_payload(&[(0.6, "composition"), (0.4, "pacing")]),
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create v1");
    svc.enable_version(&v1.id, &trace)
        .await
        .expect("enable v1");

    // 新版本复用同模型；旧版本的维度与权重在数据库中保持不变。
    let v2 = svc
        .create_version(
            CreateModelVersionInput {
                scoring_model_id: model.id.clone(),
                dimensions: dimensions_payload(&[(0.5, "composition"), (0.5, "pacing")]),
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create v2");

    let v1_weights: Vec<(String, f64)> = sqlx::query_as(
        "SELECT d.dimension_code, md.weight
         FROM scoring_model_dimensions md
         JOIN scoring_dimensions d ON d.id = md.dimension_id
         WHERE md.model_version_id = ? ORDER BY md.sort_order",
    )
    .bind(&v1.id)
    .fetch_all(&pool)
    .await
    .expect("query v1 weights");
    assert_eq!(v1_weights.len(), 2);
    assert_eq!(v1_weights[0].1, 0.6);
    assert_eq!(v1_weights[1].1, 0.4);

    let v2_weights: Vec<f64> = sqlx::query_as(
        "SELECT md.weight FROM scoring_model_dimensions md WHERE md.model_version_id = ? ORDER BY md.sort_order",
    )
    .bind(&v2.id)
    .fetch_all(&pool)
    .await
    .expect("query v2 weights")
    .into_iter()
    .map(|(w,): (f64,)| w)
    .collect();
    assert_eq!(v2_weights, vec![0.5, 0.5]);

    cleanup(&path);
}

#[tokio::test]
async fn full_scoring_flow_and_compare() {
    let path = temp_db_path();
    let pool = apply_all(&path).await;
    seed_project(&pool).await;
    let trace = TraceId::generate();
    let svc = service(&pool);

    let model = svc
        .create_model(
            CreateScoringModelInput {
                model_code: "marketing-score".to_owned(),
                model_name: "营销传播评分模型".to_owned(),
                model_category: "marketing".to_owned(),
                description: None,
                applicable_scope: None,
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create model");
    let version = svc
        .create_version(
            CreateModelVersionInput {
                scoring_model_id: model.id.clone(),
                dimensions: dimensions_payload(&[
                    (0.5, "hook"),
                    (0.3, "value"),
                    (0.2, "finish"),
                ]),
                created_by: None,
            },
            &trace,
        )
        .await
        .expect("create version");
    svc.enable_version(&version.id, &trace)
        .await
        .expect("enable version");

    let run = svc
        .create_run(
            CreateScoringRunInput {
                project_id: "proj-1".to_owned(),
                target_type: "marketing".to_owned(),
                target_id: "campaign-1".to_owned(),
                target_version_id: None,
                model_version_id: version.id.clone(),
                scoring_method: "hybrid".to_owned(),
                scored_by: None,
                source_run_id: None,
            },
            &trace,
        )
        .await
        .expect("create run");
    let detail = svc
        .execute_run(
            ExecuteScoringRunInput {
                run_id: run.id.clone(),
                items: vec![
                    ExecuteItemInput {
                        dimension_code: "hook".to_owned(),
                        score: 80.0,
                        explanation: None,
                        confidence_level: Some("high".to_owned()),
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                    ExecuteItemInput {
                        dimension_code: "value".to_owned(),
                        score: 90.0,
                        explanation: None,
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                    ExecuteItemInput {
                        dimension_code: "finish".to_owned(),
                        score: 70.0,
                        explanation: None,
                        confidence_level: None,
                        improvement_suggestion: None,
                        evidence_ids: vec![],
                    },
                ],
            },
            &trace,
        )
        .await
        .expect("execute run");

    assert_eq!(detail.run.evaluation_status.as_str(), "completed");
    // 0.5*80 + 0.3*90 + 0.2*70 = 40 + 27 + 14 = 81。
    assert_eq!(detail.run.total_score, Some(81.0));
    assert_eq!(detail.items.len(), 3);

    let listed = svc
        .list_runs("proj-1", Some("marketing"), Some("campaign-1"), &trace)
        .await
        .expect("list runs");
    assert_eq!(listed.len(), 1);

    // 第二次评分（同一对象）用于比较。
    let second = svc
        .create_run(
            CreateScoringRunInput {
                project_id: "proj-1".to_owned(),
                target_type: "marketing".to_owned(),
                target_id: "campaign-1".to_owned(),
                target_version_id: None,
                model_version_id: version.id.clone(),
                scoring_method: "ai_assisted".to_owned(),
                scored_by: None,
                source_run_id: None,
            },
            &trace,
        )
        .await
        .expect("create second run");
    svc.execute_run(
        ExecuteScoringRunInput {
            run_id: second.id.clone(),
            items: vec![
                ExecuteItemInput {
                    dimension_code: "hook".to_owned(),
                    score: 70.0,
                    explanation: None,
                    confidence_level: None,
                    improvement_suggestion: None,
                    evidence_ids: vec![],
                },
                ExecuteItemInput {
                    dimension_code: "value".to_owned(),
                    score: 80.0,
                    explanation: None,
                    confidence_level: None,
                    improvement_suggestion: None,
                    evidence_ids: vec![],
                },
                ExecuteItemInput {
                    dimension_code: "finish".to_owned(),
                    score: 60.0,
                    explanation: None,
                    confidence_level: None,
                    improvement_suggestion: None,
                    evidence_ids: vec![],
                },
            ],
        },
        &trace,
    )
    .await
    .expect("execute second run");

    let (left, right) = svc
        .compare(&run.id, &second.id, &trace)
        .await
        .expect("compare runs");
    assert_eq!(left.run.total_score, Some(81.0));
    assert_eq!(right.run.total_score, Some(71.0));

    cleanup(&path);
}
