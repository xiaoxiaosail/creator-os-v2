//! 创作实验仓储的 SQLite 适配器（实现 `domain::experiments` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，适配器把底层约束
//! 错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::experiments::{
    ExperimentMetricRecord, ExperimentProjectRecord, ExperimentRecord, ExperimentRepository,
    ExperimentResultRecord, ExperimentType, ExperimentUpdate, ExperimentVariantRecord,
    NewExperiment, NewExperimentMetric, NewExperimentProject, NewExperimentResult,
    NewExperimentVariant, VariantType,
};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const EXPERIMENT_COLUMNS: &str = "
    id, experiment_name, objective, hypothesis, experiment_type, experiment_status,
    start_at, end_at, created_at
";

const VARIANT_COLUMNS: &str = "
    id, experiment_id, variant_name, variant_type, variable_configuration_json
";

const PROJECT_COLUMNS: &str = "
    id, experiment_id, variant_id, project_id
";

const METRIC_COLUMNS: &str = "
    id, experiment_id, metric_code, evaluation_method
";

const RESULT_COLUMNS: &str = "
    id, experiment_id, result_summary, statistical_result_json, limitations, conclusion, created_at
";

/// 创作实验 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteExperimentRepository {
    pool: SqlitePool,
}

impl SqliteExperimentRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ExperimentRepository for SqliteExperimentRepository {
    async fn create_experiment(
        &self,
        experiment: &NewExperiment,
    ) -> Result<ExperimentRecord, AppError> {
        sqlx::query(
            "INSERT INTO experiments
                (id, experiment_name, objective, hypothesis, experiment_type, experiment_status,
                 start_at, end_at, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&experiment.id)
        .bind(&experiment.experiment_name)
        .bind(&experiment.objective)
        .bind(&experiment.hypothesis)
        .bind(experiment.experiment_type.as_str())
        .bind(experiment.status.as_str())
        .bind(&experiment.start_at)
        .bind(&experiment.end_at)
        .bind(&experiment.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ExperimentRecord {
            id: experiment.id.clone(),
            experiment_name: experiment.experiment_name.clone(),
            objective: experiment.objective.clone(),
            hypothesis: experiment.hypothesis.clone(),
            experiment_type: experiment.experiment_type,
            status: experiment.status,
            start_at: experiment.start_at.clone(),
            end_at: experiment.end_at.clone(),
            created_at: experiment.created_at.clone(),
        })
    }

    async fn find_experiment(&self, id: &str) -> Result<Option<ExperimentRecord>, AppError> {
        let sql = format!("SELECT {EXPERIMENT_COLUMNS} FROM experiments WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_experiment(&r)).transpose()
    }

    async fn list_experiments(
        &self,
        status: Option<&str>,
    ) -> Result<Vec<ExperimentRecord>, AppError> {
        let sql = match status {
            Some(_) => format!(
                "SELECT {EXPERIMENT_COLUMNS} FROM experiments
                 WHERE experiment_status = ? ORDER BY created_at DESC, id DESC"
            ),
            None => format!(
                "SELECT {EXPERIMENT_COLUMNS} FROM experiments
                 ORDER BY created_at DESC, id DESC"
            ),
        };
        let query = sqlx::query(AssertSqlSafe(sql));
        let query = match status {
            Some(value) => query.bind(value),
            None => query,
        };
        let rows = query.fetch_all(&self.pool).await.map_err(map_sqlx)?;
        rows.iter().map(row_to_experiment).collect()
    }

    async fn update_experiment(
        &self,
        id: &str,
        update: &ExperimentUpdate,
        _updated_at: &str,
    ) -> Result<u32, AppError> {
        let status = update.status.map(|status| status.as_str());
        let result = sqlx::query(
            "UPDATE experiments
             SET experiment_name = COALESCE(?, experiment_name),
                 objective = COALESCE(?, objective),
                 hypothesis = COALESCE(?, hypothesis),
                 experiment_status = COALESCE(?, experiment_status),
                 start_at = COALESCE(?, start_at),
                 end_at = COALESCE(?, end_at)
             WHERE id = ?",
        )
        .bind(update.experiment_name.as_deref())
        .bind(update.objective.as_deref())
        .bind(update.hypothesis.as_deref())
        .bind(status)
        .bind(update.start_at.as_deref())
        .bind(update.end_at.as_deref())
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected() as u32)
    }

    async fn create_variant(
        &self,
        variant: &NewExperimentVariant,
    ) -> Result<ExperimentVariantRecord, AppError> {
        sqlx::query(
            "INSERT INTO experiment_variants
                (id, experiment_id, variant_name, variant_type, variable_configuration_json)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&variant.id)
        .bind(&variant.experiment_id)
        .bind(&variant.variant_name)
        .bind(variant.variant_type.as_str())
        .bind(&variant.variable_configuration_json)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ExperimentVariantRecord {
            id: variant.id.clone(),
            experiment_id: variant.experiment_id.clone(),
            variant_name: variant.variant_name.clone(),
            variant_type: variant.variant_type,
            variable_configuration_json: variant.variable_configuration_json.clone(),
        })
    }

    async fn list_variants(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentVariantRecord>, AppError> {
        let sql = format!(
            "SELECT {VARIANT_COLUMNS} FROM experiment_variants
             WHERE experiment_id = ? ORDER BY variant_name ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(experiment_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_variant).collect()
    }

    async fn add_project(
        &self,
        project: &NewExperimentProject,
    ) -> Result<ExperimentProjectRecord, AppError> {
        sqlx::query(
            "INSERT INTO experiment_projects
                (id, experiment_id, variant_id, project_id)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&project.id)
        .bind(&project.experiment_id)
        .bind(&project.variant_id)
        .bind(&project.project_id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ExperimentProjectRecord {
            id: project.id.clone(),
            experiment_id: project.experiment_id.clone(),
            variant_id: project.variant_id.clone(),
            project_id: project.project_id.clone(),
        })
    }

    async fn list_projects(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentProjectRecord>, AppError> {
        let sql = format!(
            "SELECT {PROJECT_COLUMNS} FROM experiment_projects
             WHERE experiment_id = ? ORDER BY id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(experiment_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_project).collect()
    }

    async fn add_metric(
        &self,
        metric: &NewExperimentMetric,
    ) -> Result<ExperimentMetricRecord, AppError> {
        sqlx::query(
            "INSERT INTO experiment_metrics
                (id, experiment_id, metric_code, evaluation_method)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&metric.id)
        .bind(&metric.experiment_id)
        .bind(&metric.metric_code)
        .bind(&metric.evaluation_method)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ExperimentMetricRecord {
            id: metric.id.clone(),
            experiment_id: metric.experiment_id.clone(),
            metric_code: metric.metric_code.clone(),
            evaluation_method: metric.evaluation_method.clone(),
        })
    }

    async fn list_metrics(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentMetricRecord>, AppError> {
        let sql = format!(
            "SELECT {METRIC_COLUMNS} FROM experiment_metrics
             WHERE experiment_id = ? ORDER BY metric_code ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(experiment_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_metric).collect()
    }

    async fn create_result(
        &self,
        result: &NewExperimentResult,
    ) -> Result<ExperimentResultRecord, AppError> {
        sqlx::query(
            "INSERT INTO experiment_results
                (id, experiment_id, result_summary, statistical_result_json, limitations,
                 conclusion, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&result.id)
        .bind(&result.experiment_id)
        .bind(&result.result_summary)
        .bind(&result.statistical_result_json)
        .bind(&result.limitations)
        .bind(&result.conclusion)
        .bind(&result.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ExperimentResultRecord {
            id: result.id.clone(),
            experiment_id: result.experiment_id.clone(),
            result_summary: result.result_summary.clone(),
            statistical_result_json: result.statistical_result_json.clone(),
            limitations: result.limitations.clone(),
            conclusion: result.conclusion.clone(),
            created_at: result.created_at.clone(),
        })
    }

    async fn list_results(
        &self,
        experiment_id: &str,
    ) -> Result<Vec<ExperimentResultRecord>, AppError> {
        let sql = format!(
            "SELECT {RESULT_COLUMNS} FROM experiment_results
             WHERE experiment_id = ? ORDER BY created_at DESC, id DESC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(experiment_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_result).collect()
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn corrupt() -> AppError {
    AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate())
}

fn row_to_experiment(row: &SqliteRow) -> Result<ExperimentRecord, AppError> {
    let type_code: String = row.try_get("experiment_type").map_err(map_sqlx)?;
    let type_value = ExperimentType::from_code(&type_code).ok_or_else(corrupt)?;
    let status_code: String = row.try_get("experiment_status").map_err(map_sqlx)?;
    let status =
        domain::experiments::ExperimentStatus::from_code(&status_code).ok_or_else(corrupt)?;
    Ok(ExperimentRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        experiment_name: row.try_get("experiment_name").map_err(map_sqlx)?,
        objective: row.try_get("objective").map_err(map_sqlx)?,
        hypothesis: row.try_get("hypothesis").map_err(map_sqlx)?,
        experiment_type: type_value,
        status,
        start_at: row.try_get("start_at").map_err(map_sqlx)?,
        end_at: row.try_get("end_at").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_variant(row: &SqliteRow) -> Result<ExperimentVariantRecord, AppError> {
    let type_code: String = row.try_get("variant_type").map_err(map_sqlx)?;
    let variant_type = VariantType::from_code(&type_code).ok_or_else(corrupt)?;
    Ok(ExperimentVariantRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        experiment_id: row.try_get("experiment_id").map_err(map_sqlx)?,
        variant_name: row.try_get("variant_name").map_err(map_sqlx)?,
        variant_type,
        variable_configuration_json: row
            .try_get("variable_configuration_json")
            .map_err(map_sqlx)?,
    })
}

fn row_to_project(row: &SqliteRow) -> Result<ExperimentProjectRecord, AppError> {
    Ok(ExperimentProjectRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        experiment_id: row.try_get("experiment_id").map_err(map_sqlx)?,
        variant_id: row.try_get("variant_id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
    })
}

fn row_to_metric(row: &SqliteRow) -> Result<ExperimentMetricRecord, AppError> {
    Ok(ExperimentMetricRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        experiment_id: row.try_get("experiment_id").map_err(map_sqlx)?,
        metric_code: row.try_get("metric_code").map_err(map_sqlx)?,
        evaluation_method: row.try_get("evaluation_method").map_err(map_sqlx)?,
    })
}

fn row_to_result(row: &SqliteRow) -> Result<ExperimentResultRecord, AppError> {
    Ok(ExperimentResultRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        experiment_id: row.try_get("experiment_id").map_err(map_sqlx)?,
        result_summary: row.try_get("result_summary").map_err(map_sqlx)?,
        statistical_result_json: row.try_get("statistical_result_json").map_err(map_sqlx)?,
        limitations: row.try_get("limitations").map_err(map_sqlx)?,
        conclusion: row.try_get("conclusion").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
