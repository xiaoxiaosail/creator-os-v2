//! 评分域仓储的 SQLite 适配器（实现 `domain::scoring` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，适配器把底层约束
//! 错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::scoring::{
    ConfidenceLevel, EvaluationStatus, ModelCategory, ModelStatus, NewScoringDimension,
    NewScoringEvidenceLink, NewScoringExperiment, NewScoringModel, NewScoringModelDimension,
    NewScoringModelVersion, NewScoringRun, NewScoringItem, ScoringDimensionRecord,
    ScoringEvidenceLinkRecord, ScoringItemRecord, ScoringModelDimensionRecord,
    ScoringModelExperimentRecord, ScoringModelRecord, ScoringModelRepository,
    ScoringModelVersionRecord, ScoringRunRecord, ScoringRunRepository, ScoringMethod, TargetType,
};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const MODEL_COLUMNS: &str = "
    id, model_code, model_name, model_category, description, applicable_scope, status, created_at
";

const VERSION_COLUMNS: &str = "
    id, scoring_model_id, version_number, version_status, effective_from, created_by, created_at
";

const DIMENSION_COLUMNS: &str = "
    id, dimension_code, dimension_name, description, parent_dimension_id
";

const MODEL_DIMENSION_COLUMNS: &str = "
    id, model_version_id, dimension_id, weight, scoring_method, evaluation_rules_json, sort_order
";

const RUN_COLUMNS: &str = "
    id, project_id, target_type, target_id, target_version_id, model_version_id, total_score,
    evaluation_status, evidence_coverage, scoring_method, scored_by, source_run_id, created_at
";

const ITEM_COLUMNS: &str = "
    id, scoring_run_id, dimension_id, score, weight, weighted_score, explanation,
    confidence_level, improvement_suggestion
";

const LINK_COLUMNS: &str = "
    id, scoring_item_id, evidence_id, relevance_note
";

const EXPERIMENT_COLUMNS: &str = "
    id, model_version_id, experiment_name, hypothesis, test_method, experiment_result, created_at
";

/// 评分模型 / 版本 / 维度配置 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteScoringModelRepository {
    pool: SqlitePool,
}

impl SqliteScoringModelRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ScoringModelRepository for SqliteScoringModelRepository {
    async fn create_model(
        &self,
        model: &NewScoringModel,
    ) -> Result<ScoringModelRecord, AppError> {
        sqlx::query(
            "INSERT INTO scoring_models
                (id, model_code, model_name, model_category, description, applicable_scope,
                 status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'draft', ?)",
        )
        .bind(&model.id)
        .bind(&model.model_code)
        .bind(&model.model_name)
        .bind(model.model_category.as_str())
        .bind(&model.description)
        .bind(&model.applicable_scope)
        .bind(&model.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ScoringModelRecord {
            id: model.id.clone(),
            model_code: model.model_code.clone(),
            model_name: model.model_name.clone(),
            model_category: model.model_category,
            description: model.description.clone(),
            applicable_scope: model.applicable_scope.clone(),
            status: ModelStatus::Draft,
            created_at: model.created_at.clone(),
        })
    }

    async fn find_model(&self, id: &str) -> Result<Option<ScoringModelRecord>, AppError> {
        let sql = format!("SELECT {MODEL_COLUMNS} FROM scoring_models WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(row_to_model).transpose()
    }

    async fn list_models(&self) -> Result<Vec<ScoringModelRecord>, AppError> {
        let sql = format!(
            "SELECT {MODEL_COLUMNS} FROM scoring_models ORDER BY model_code ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_model).collect()
    }

    async fn create_version(
        &self,
        version: &NewScoringModelVersion,
    ) -> Result<ScoringModelVersionRecord, AppError> {
        sqlx::query(
            "INSERT INTO scoring_model_versions
                (id, scoring_model_id, version_number, version_status, effective_from,
                 created_by, created_at)
             VALUES (?, ?, ?, 'draft', ?, ?, ?)",
        )
        .bind(&version.id)
        .bind(&version.scoring_model_id)
        .bind(version.version_number)
        .bind(&version.effective_from)
        .bind(&version.created_by)
        .bind(&version.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ScoringModelVersionRecord {
            id: version.id.clone(),
            scoring_model_id: version.scoring_model_id.clone(),
            version_number: version.version_number,
            version_status: ModelStatus::Draft,
            effective_from: version.effective_from.clone(),
            created_by: version.created_by.clone(),
            created_at: version.created_at.clone(),
        })
    }

    async fn find_version(
        &self,
        id: &str,
    ) -> Result<Option<ScoringModelVersionRecord>, AppError> {
        let sql = format!("SELECT {VERSION_COLUMNS} FROM scoring_model_versions WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(row_to_version).transpose()
    }

    async fn list_versions(
        &self,
        model_id: &str,
    ) -> Result<Vec<ScoringModelVersionRecord>, AppError> {
        let sql = format!(
            "SELECT {VERSION_COLUMNS} FROM scoring_model_versions
             WHERE scoring_model_id = ? ORDER BY version_number ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(model_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_version).collect()
    }

    async fn update_version_status(
        &self,
        id: &str,
        status: ModelStatus,
    ) -> Result<u32, AppError> {
        let result = sqlx::query(
            "UPDATE scoring_model_versions SET version_status = ? WHERE id = ?",
        )
        .bind(status.as_str())
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(result.rows_affected() as u32)
    }

    async fn find_dimension(
        &self,
        code: &str,
    ) -> Result<Option<ScoringDimensionRecord>, AppError> {
        let sql = format!("SELECT {DIMENSION_COLUMNS} FROM scoring_dimensions WHERE dimension_code = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(code)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(row_to_dimension).transpose()
    }

    async fn create_dimension(
        &self,
        dimension: &NewScoringDimension,
    ) -> Result<ScoringDimensionRecord, AppError> {
        sqlx::query(
            "INSERT INTO scoring_dimensions
                (id, dimension_code, dimension_name, description, parent_dimension_id)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&dimension.id)
        .bind(&dimension.dimension_code)
        .bind(&dimension.dimension_name)
        .bind(&dimension.description)
        .bind(&dimension.parent_dimension_id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ScoringDimensionRecord {
            id: dimension.id.clone(),
            dimension_code: dimension.dimension_code.clone(),
            dimension_name: dimension.dimension_name.clone(),
            description: dimension.description.clone(),
            parent_dimension_id: dimension.parent_dimension_id.clone(),
        })
    }

    async fn list_version_dimensions(
        &self,
        version_id: &str,
    ) -> Result<Vec<ScoringModelDimensionRecord>, AppError> {
        let sql = format!(
            "SELECT {MODEL_DIMENSION_COLUMNS} FROM scoring_model_dimensions
             WHERE model_version_id = ? ORDER BY sort_order ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(version_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_model_dimension).collect()
    }

    async fn add_version_dimension(
        &self,
        dimension: &NewScoringModelDimension,
    ) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO scoring_model_dimensions
                (id, model_version_id, dimension_id, weight, scoring_method,
                 evaluation_rules_json, sort_order)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&dimension.id)
        .bind(&dimension.model_version_id)
        .bind(&dimension.dimension_id)
        .bind(dimension.weight)
        .bind(dimension.scoring_method.as_str())
        .bind(&dimension.evaluation_rules_json)
        .bind(dimension.sort_order)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }
}

/// 评分运行 / 明细 / 证据关联 / 实验 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteScoringRunRepository {
    pool: SqlitePool,
}

impl SqliteScoringRunRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ScoringRunRepository for SqliteScoringRunRepository {
    async fn create_run(&self, run: &NewScoringRun) -> Result<ScoringRunRecord, AppError> {
        sqlx::query(
            "INSERT INTO scoring_runs
                (id, project_id, target_type, target_id, target_version_id, model_version_id,
                 total_score, evaluation_status, evidence_coverage, scoring_method, scored_by,
                 source_run_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, NULL, ?, NULL, ?, ?, ?, ?)",
        )
        .bind(&run.id)
        .bind(&run.project_id)
        .bind(run.target_type.as_str())
        .bind(&run.target_id)
        .bind(&run.target_version_id)
        .bind(&run.model_version_id)
        .bind(run.evaluation_status.as_str())
        .bind(run.scoring_method.as_str())
        .bind(&run.scored_by)
        .bind(&run.source_run_id)
        .bind(&run.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ScoringRunRecord {
            id: run.id.clone(),
            project_id: run.project_id.clone(),
            target_type: run.target_type,
            target_id: run.target_id.clone(),
            target_version_id: run.target_version_id.clone(),
            model_version_id: run.model_version_id.clone(),
            total_score: None,
            evaluation_status: run.evaluation_status,
            evidence_coverage: None,
            scoring_method: run.scoring_method,
            scored_by: run.scored_by.clone(),
            source_run_id: run.source_run_id.clone(),
            created_at: run.created_at.clone(),
        })
    }

    async fn find_run(&self, id: &str) -> Result<Option<ScoringRunRecord>, AppError> {
        let sql = format!("SELECT {RUN_COLUMNS} FROM scoring_runs WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(row_to_run).transpose()
    }

    async fn list_runs(
        &self,
        project_id: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
    ) -> Result<Vec<ScoringRunRecord>, AppError> {
        let mut clauses = vec!["project_id = ?"];
        if target_type.is_some() {
            clauses.push("target_type = ?");
        }
        if target_id.is_some() {
            clauses.push("target_id = ?");
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));
        let sql = format!(
            "SELECT {RUN_COLUMNS} FROM scoring_runs {where_sql} ORDER BY created_at DESC, id DESC"
        );

        let mut query = sqlx::query(AssertSqlSafe(sql)).bind(project_id);
        if let Some(target_type) = target_type {
            query = query.bind(target_type);
        }
        if let Some(target_id) = target_id {
            query = query.bind(target_id);
        }
        let rows = query.fetch_all(&self.pool).await.map_err(map_sqlx)?;
        rows.iter().map(row_to_run).collect()
    }

    async fn update_run_result(
        &self,
        id: &str,
        total_score: Option<f64>,
        status: EvaluationStatus,
        evidence_coverage: Option<f64>,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE scoring_runs
             SET total_score = ?, evaluation_status = ?, evidence_coverage = ?
             WHERE id = ?",
        )
        .bind(total_score)
        .bind(status.as_str())
        .bind(evidence_coverage)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn add_item(&self, item: &NewScoringItem) -> Result<ScoringItemRecord, AppError> {
        sqlx::query(
            "INSERT INTO scoring_items
                (id, scoring_run_id, dimension_id, score, weight, weighted_score, explanation,
                 confidence_level, improvement_suggestion)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&item.id)
        .bind(&item.scoring_run_id)
        .bind(&item.dimension_id)
        .bind(item.score)
        .bind(item.weight)
        .bind(item.weighted_score)
        .bind(&item.explanation)
        .bind(item.confidence_level.map(|level| level.as_str()))
        .bind(&item.improvement_suggestion)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ScoringItemRecord {
            id: item.id.clone(),
            scoring_run_id: item.scoring_run_id.clone(),
            dimension_id: item.dimension_id.clone(),
            score: item.score,
            weight: item.weight,
            weighted_score: item.weighted_score,
            explanation: item.explanation.clone(),
            confidence_level: item.confidence_level,
            improvement_suggestion: item.improvement_suggestion.clone(),
        })
    }

    async fn list_items(&self, run_id: &str) -> Result<Vec<ScoringItemRecord>, AppError> {
        let sql = format!(
            "SELECT {ITEM_COLUMNS} FROM scoring_items WHERE scoring_run_id = ? ORDER BY weight DESC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(run_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_item).collect()
    }

    async fn add_evidence_link(
        &self,
        link: &NewScoringEvidenceLink,
    ) -> Result<ScoringEvidenceLinkRecord, AppError> {
        sqlx::query(
            "INSERT INTO scoring_evidence_links
                (id, scoring_item_id, evidence_id, relevance_note)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&link.id)
        .bind(&link.scoring_item_id)
        .bind(&link.evidence_id)
        .bind(&link.relevance_note)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ScoringEvidenceLinkRecord {
            id: link.id.clone(),
            scoring_item_id: link.scoring_item_id.clone(),
            evidence_id: link.evidence_id.clone(),
            relevance_note: link.relevance_note.clone(),
        })
    }

    async fn list_evidence_links(
        &self,
        item_id: &str,
    ) -> Result<Vec<ScoringEvidenceLinkRecord>, AppError> {
        let sql = format!(
            "SELECT {LINK_COLUMNS} FROM scoring_evidence_links WHERE scoring_item_id = ?"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(item_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_link).collect()
    }

    async fn create_experiment(
        &self,
        experiment: &NewScoringExperiment,
    ) -> Result<ScoringModelExperimentRecord, AppError> {
        sqlx::query(
            "INSERT INTO scoring_model_experiments
                (id, model_version_id, experiment_name, hypothesis, test_method,
                 experiment_result, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&experiment.id)
        .bind(&experiment.model_version_id)
        .bind(&experiment.experiment_name)
        .bind(&experiment.hypothesis)
        .bind(&experiment.test_method)
        .bind(&experiment.experiment_result)
        .bind(&experiment.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ScoringModelExperimentRecord {
            id: experiment.id.clone(),
            model_version_id: experiment.model_version_id.clone(),
            experiment_name: experiment.experiment_name.clone(),
            hypothesis: experiment.hypothesis.clone(),
            test_method: experiment.test_method.clone(),
            experiment_result: experiment.experiment_result.clone(),
            created_at: experiment.created_at.clone(),
        })
    }

    async fn list_experiments(
        &self,
        version_id: &str,
    ) -> Result<Vec<ScoringModelExperimentRecord>, AppError> {
        let sql = format!(
            "SELECT {EXPERIMENT_COLUMNS} FROM scoring_model_experiments
             WHERE model_version_id = ? ORDER BY created_at DESC, id DESC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(version_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_experiment).collect()
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn corrupt() -> AppError {
    AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate())
}

fn row_to_model(row: &SqliteRow) -> Result<ScoringModelRecord, AppError> {
    let category_code: String = row.try_get("model_category").map_err(map_sqlx)?;
    let category = ModelCategory::from_code(&category_code).ok_or_else(corrupt)?;
    let status_code: String = row.try_get("status").map_err(map_sqlx)?;
    let status = ModelStatus::from_code(&status_code).ok_or_else(corrupt)?;
    Ok(ScoringModelRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        model_code: row.try_get("model_code").map_err(map_sqlx)?,
        model_name: row.try_get("model_name").map_err(map_sqlx)?,
        model_category: category,
        description: row.try_get("description").map_err(map_sqlx)?,
        applicable_scope: row.try_get("applicable_scope").map_err(map_sqlx)?,
        status,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_version(row: &SqliteRow) -> Result<ScoringModelVersionRecord, AppError> {
    let status_code: String = row.try_get("version_status").map_err(map_sqlx)?;
    let version_status = ModelStatus::from_code(&status_code).ok_or_else(corrupt)?;
    Ok(ScoringModelVersionRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        scoring_model_id: row.try_get("scoring_model_id").map_err(map_sqlx)?,
        version_number: row.try_get("version_number").map_err(map_sqlx)?,
        version_status,
        effective_from: row.try_get("effective_from").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_dimension(row: &SqliteRow) -> Result<ScoringDimensionRecord, AppError> {
    Ok(ScoringDimensionRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        dimension_code: row.try_get("dimension_code").map_err(map_sqlx)?,
        dimension_name: row.try_get("dimension_name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        parent_dimension_id: row.try_get("parent_dimension_id").map_err(map_sqlx)?,
    })
}

fn row_to_model_dimension(
    row: &SqliteRow,
) -> Result<ScoringModelDimensionRecord, AppError> {
    let method_code: String = row.try_get("scoring_method").map_err(map_sqlx)?;
    let scoring_method = ScoringMethod::from_code(&method_code).ok_or_else(corrupt)?;
    Ok(ScoringModelDimensionRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        model_version_id: row.try_get("model_version_id").map_err(map_sqlx)?,
        dimension_id: row.try_get("dimension_id").map_err(map_sqlx)?,
        weight: row.try_get("weight").map_err(map_sqlx)?,
        scoring_method,
        evaluation_rules_json: row.try_get("evaluation_rules_json").map_err(map_sqlx)?,
        sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
    })
}

fn row_to_run(row: &SqliteRow) -> Result<ScoringRunRecord, AppError> {
    let target_code: String = row.try_get("target_type").map_err(map_sqlx)?;
    let target_type = TargetType::from_code(&target_code).ok_or_else(corrupt)?;
    let status_code: String = row.try_get("evaluation_status").map_err(map_sqlx)?;
    let evaluation_status = EvaluationStatus::from_code(&status_code).ok_or_else(corrupt)?;
    let method_code: String = row.try_get("scoring_method").map_err(map_sqlx)?;
    let scoring_method = ScoringMethod::from_code(&method_code).ok_or_else(corrupt)?;
    Ok(ScoringRunRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        target_type,
        target_id: row.try_get("target_id").map_err(map_sqlx)?,
        target_version_id: row.try_get("target_version_id").map_err(map_sqlx)?,
        model_version_id: row.try_get("model_version_id").map_err(map_sqlx)?,
        total_score: row.try_get("total_score").map_err(map_sqlx)?,
        evaluation_status,
        evidence_coverage: row.try_get("evidence_coverage").map_err(map_sqlx)?,
        scoring_method,
        scored_by: row.try_get("scored_by").map_err(map_sqlx)?,
        source_run_id: row.try_get("source_run_id").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_item(row: &SqliteRow) -> Result<ScoringItemRecord, AppError> {
    let confidence_code: Option<String> = row.try_get("confidence_level").map_err(map_sqlx)?;
    let confidence_level = match confidence_code.as_deref() {
        Some(code) => Some(ConfidenceLevel::from_code(code).ok_or_else(corrupt)?),
        None => None,
    };
    Ok(ScoringItemRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        scoring_run_id: row.try_get("scoring_run_id").map_err(map_sqlx)?,
        dimension_id: row.try_get("dimension_id").map_err(map_sqlx)?,
        score: row.try_get("score").map_err(map_sqlx)?,
        weight: row.try_get("weight").map_err(map_sqlx)?,
        weighted_score: row.try_get("weighted_score").map_err(map_sqlx)?,
        explanation: row.try_get("explanation").map_err(map_sqlx)?,
        confidence_level,
        improvement_suggestion: row.try_get("improvement_suggestion").map_err(map_sqlx)?,
    })
}

fn row_to_link(row: &SqliteRow) -> Result<ScoringEvidenceLinkRecord, AppError> {
    Ok(ScoringEvidenceLinkRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        scoring_item_id: row.try_get("scoring_item_id").map_err(map_sqlx)?,
        evidence_id: row.try_get("evidence_id").map_err(map_sqlx)?,
        relevance_note: row.try_get("relevance_note").map_err(map_sqlx)?,
    })
}

fn row_to_experiment(
    row: &SqliteRow,
) -> Result<ScoringModelExperimentRecord, AppError> {
    Ok(ScoringModelExperimentRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        model_version_id: row.try_get("model_version_id").map_err(map_sqlx)?,
        experiment_name: row.try_get("experiment_name").map_err(map_sqlx)?,
        hypothesis: row.try_get("hypothesis").map_err(map_sqlx)?,
        test_method: row.try_get("test_method").map_err(map_sqlx)?,
        experiment_result: row.try_get("experiment_result").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
