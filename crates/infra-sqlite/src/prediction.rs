//! 预测域仓储的 SQLite 适配器（实现 `domain::prediction` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，适配器把底层约束
//! 错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::prediction::{
    AlgorithmType, FeatureSnapshotRecord, ModelCalibrationRecord, NewFeatureSnapshot,
    NewModelCalibration, NewPredictionFeature, NewPredictionModel, NewPredictionModelVersion,
    NewPredictionResult, NewPredictionRun, PredictionErrorRecord, PredictionFeatureRecord,
    PredictionModelRecord, PredictionModelRepository, PredictionModelStatus,
    PredictionModelVersionRecord, PredictionResultRecord, PredictionRunRecord,
    PredictionRunRepository, PredictionStatus, PredictionTargetType, ScenarioType,
};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const MODEL_COLUMNS: &str = "
    id, model_code, model_name, platform_id, model_type, description, status, created_at
";

const VERSION_COLUMNS: &str = "
    id, prediction_model_id, version_number, algorithm_type, feature_schema_version,
    model_parameters_json, training_data_period, validation_method, version_status, created_at
";

const FEATURE_COLUMNS: &str = "
    id, feature_code, feature_name, feature_group, data_type, description, availability_rule
";

const RUN_COLUMNS: &str = "
    id, project_id, prediction_model_version_id, target_type, target_id, target_version_id,
    prediction_time, prediction_horizon, platform_id, prediction_status, data_cutoff_at,
    feature_snapshot_id, created_at
";

const RESULT_COLUMNS: &str = "
    id, prediction_run_id, metric_code, predicted_value, lower_bound, upper_bound,
    confidence_level, scenario_type, probability, unit, created_at
";

const SNAPSHOT_COLUMNS: &str = "
    id, prediction_run_id, feature_schema_version, feature_values_json, source_summary_json,
    created_at
";

const ERROR_COLUMNS: &str = "
    id, prediction_run_id, actual_observation_id, metric_code, absolute_error, relative_error,
    interval_covered, calculated_at
";

const CALIBRATION_COLUMNS: &str = "
    id, prediction_model_version_id, calibration_period_start, calibration_period_end,
    calibration_method, calibration_parameters_json, validation_result_json, calibration_status,
    created_at
";

/// 预测模型 / 版本 / 特征 / 校准 SQLite 仓储。
#[derive(Clone)]
pub struct SqlitePredictionModelRepository {
    pool: SqlitePool,
}

impl SqlitePredictionModelRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl PredictionModelRepository for SqlitePredictionModelRepository {
    async fn create_model(
        &self,
        model: &NewPredictionModel,
    ) -> Result<PredictionModelRecord, AppError> {
        sqlx::query(
            "INSERT INTO prediction_models
                (id, model_code, model_name, platform_id, model_type, description, status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'draft', ?)",
        )
        .bind(&model.id)
        .bind(&model.model_code)
        .bind(&model.model_name)
        .bind(&model.platform_id)
        .bind(&model.model_type)
        .bind(&model.description)
        .bind(&model.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PredictionModelRecord {
            id: model.id.clone(),
            model_code: model.model_code.clone(),
            model_name: model.model_name.clone(),
            platform_id: model.platform_id.clone(),
            model_type: model.model_type.clone(),
            description: model.description.clone(),
            status: PredictionModelStatus::Draft,
            created_at: model.created_at.clone(),
        })
    }

    async fn find_model(&self, id: &str) -> Result<Option<PredictionModelRecord>, AppError> {
        let sql = format!("SELECT {MODEL_COLUMNS} FROM prediction_models WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_model(&r)).transpose()
    }

    async fn list_models(&self) -> Result<Vec<PredictionModelRecord>, AppError> {
        let sql = format!("SELECT {MODEL_COLUMNS} FROM prediction_models ORDER BY model_code ASC");
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_model).collect()
    }

    async fn create_version(
        &self,
        version: &NewPredictionModelVersion,
    ) -> Result<PredictionModelVersionRecord, AppError> {
        sqlx::query(
            "INSERT INTO prediction_model_versions
                (id, prediction_model_id, version_number, algorithm_type, feature_schema_version,
                 model_parameters_json, training_data_period, validation_method, version_status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'draft', ?)",
        )
        .bind(&version.id)
        .bind(&version.prediction_model_id)
        .bind(version.version_number)
        .bind(version.algorithm_type.as_str())
        .bind(&version.feature_schema_version)
        .bind(&version.model_parameters_json)
        .bind(&version.training_data_period)
        .bind(&version.validation_method)
        .bind(&version.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PredictionModelVersionRecord {
            id: version.id.clone(),
            prediction_model_id: version.prediction_model_id.clone(),
            version_number: version.version_number,
            algorithm_type: version.algorithm_type,
            feature_schema_version: version.feature_schema_version.clone(),
            model_parameters_json: version.model_parameters_json.clone(),
            training_data_period: version.training_data_period.clone(),
            validation_method: version.validation_method.clone(),
            version_status: PredictionModelStatus::Draft,
            created_at: version.created_at.clone(),
        })
    }

    async fn find_version(
        &self,
        id: &str,
    ) -> Result<Option<PredictionModelVersionRecord>, AppError> {
        let sql = format!("SELECT {VERSION_COLUMNS} FROM prediction_model_versions WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_version(&r)).transpose()
    }

    async fn list_versions(
        &self,
        model_id: &str,
    ) -> Result<Vec<PredictionModelVersionRecord>, AppError> {
        let sql = format!(
            "SELECT {VERSION_COLUMNS} FROM prediction_model_versions
             WHERE prediction_model_id = ? ORDER BY version_number ASC"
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
        status: PredictionModelStatus,
    ) -> Result<u32, AppError> {
        let result =
            sqlx::query("UPDATE prediction_model_versions SET version_status = ? WHERE id = ?")
                .bind(status.as_str())
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx)?;
        Ok(result.rows_affected() as u32)
    }

    async fn find_feature(&self, code: &str) -> Result<Option<PredictionFeatureRecord>, AppError> {
        let sql =
            format!("SELECT {FEATURE_COLUMNS} FROM prediction_features WHERE feature_code = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(code)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_feature(&r)).transpose()
    }

    async fn create_feature(
        &self,
        feature: &NewPredictionFeature,
    ) -> Result<PredictionFeatureRecord, AppError> {
        sqlx::query(
            "INSERT INTO prediction_features
                (id, feature_code, feature_name, feature_group, data_type, description, availability_rule)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&feature.id)
        .bind(&feature.feature_code)
        .bind(&feature.feature_name)
        .bind(feature.feature_group.as_str())
        .bind(feature.data_type.as_str())
        .bind(&feature.description)
        .bind(&feature.availability_rule)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PredictionFeatureRecord {
            id: feature.id.clone(),
            feature_code: feature.feature_code.clone(),
            feature_name: feature.feature_name.clone(),
            feature_group: feature.feature_group,
            data_type: feature.data_type,
            description: feature.description.clone(),
            availability_rule: feature.availability_rule.clone(),
        })
    }

    async fn list_features(&self) -> Result<Vec<PredictionFeatureRecord>, AppError> {
        let sql =
            format!("SELECT {FEATURE_COLUMNS} FROM prediction_features ORDER BY feature_code ASC");
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_feature).collect()
    }

    async fn create_calibration(
        &self,
        calibration: &NewModelCalibration,
    ) -> Result<ModelCalibrationRecord, AppError> {
        sqlx::query(
            "INSERT INTO model_calibrations
                (id, prediction_model_version_id, calibration_period_start, calibration_period_end,
                 calibration_method, calibration_parameters_json, validation_result_json,
                 calibration_status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&calibration.id)
        .bind(&calibration.prediction_model_version_id)
        .bind(&calibration.calibration_period_start)
        .bind(&calibration.calibration_period_end)
        .bind(&calibration.calibration_method)
        .bind(&calibration.calibration_parameters_json)
        .bind(&calibration.validation_result_json)
        .bind(&calibration.calibration_status)
        .bind(&calibration.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(ModelCalibrationRecord {
            id: calibration.id.clone(),
            prediction_model_version_id: calibration.prediction_model_version_id.clone(),
            calibration_period_start: calibration.calibration_period_start.clone(),
            calibration_period_end: calibration.calibration_period_end.clone(),
            calibration_method: calibration.calibration_method.clone(),
            calibration_parameters_json: calibration.calibration_parameters_json.clone(),
            validation_result_json: calibration.validation_result_json.clone(),
            calibration_status: calibration.calibration_status.clone(),
            created_at: calibration.created_at.clone(),
        })
    }

    async fn list_calibrations(
        &self,
        version_id: &str,
    ) -> Result<Vec<ModelCalibrationRecord>, AppError> {
        let sql = format!(
            "SELECT {CALIBRATION_COLUMNS} FROM model_calibrations
             WHERE prediction_model_version_id = ? ORDER BY created_at DESC, id DESC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(version_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_calibration).collect()
    }
}

/// 预测运行 / 结果 / 快照 / 误差 SQLite 仓储。
#[derive(Clone)]
pub struct SqlitePredictionRunRepository {
    pool: SqlitePool,
}

impl SqlitePredictionRunRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl PredictionRunRepository for SqlitePredictionRunRepository {
    async fn create_run(&self, run: &NewPredictionRun) -> Result<PredictionRunRecord, AppError> {
        sqlx::query(
            "INSERT INTO prediction_runs
                (id, project_id, prediction_model_version_id, target_type, target_id, target_version_id,
                 prediction_time, prediction_horizon, platform_id, prediction_status, data_cutoff_at,
                 feature_snapshot_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&run.id)
        .bind(&run.project_id)
        .bind(&run.prediction_model_version_id)
        .bind(run.target_type.as_str())
        .bind(&run.target_id)
        .bind(&run.target_version_id)
        .bind(&run.prediction_time)
        .bind(&run.prediction_horizon)
        .bind(&run.platform_id)
        .bind(run.prediction_status.as_str())
        .bind(&run.data_cutoff_at)
        .bind(&run.feature_snapshot_id)
        .bind(&run.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PredictionRunRecord {
            id: run.id.clone(),
            project_id: run.project_id.clone(),
            prediction_model_version_id: run.prediction_model_version_id.clone(),
            target_type: run.target_type,
            target_id: run.target_id.clone(),
            target_version_id: run.target_version_id.clone(),
            prediction_time: run.prediction_time.clone(),
            prediction_horizon: run.prediction_horizon.clone(),
            platform_id: run.platform_id.clone(),
            prediction_status: run.prediction_status,
            data_cutoff_at: run.data_cutoff_at.clone(),
            feature_snapshot_id: run.feature_snapshot_id.clone(),
            created_at: run.created_at.clone(),
        })
    }

    async fn find_run(&self, id: &str) -> Result<Option<PredictionRunRecord>, AppError> {
        let sql = format!("SELECT {RUN_COLUMNS} FROM prediction_runs WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_run(&r)).transpose()
    }

    async fn list_runs(
        &self,
        project_id: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
    ) -> Result<Vec<PredictionRunRecord>, AppError> {
        let mut clauses = vec!["project_id = ?"];
        if target_type.is_some() {
            clauses.push("target_type = ?");
        }
        if target_id.is_some() {
            clauses.push("target_id = ?");
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));
        let sql = format!(
            "SELECT {RUN_COLUMNS} FROM prediction_runs {where_sql} ORDER BY created_at DESC, id DESC"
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

    async fn update_run_status(
        &self,
        id: &str,
        status: PredictionStatus,
        feature_snapshot_id: Option<&str>,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE prediction_runs
             SET prediction_status = ?, feature_snapshot_id = ? WHERE id = ?",
        )
        .bind(status.as_str())
        .bind(feature_snapshot_id)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn add_result(
        &self,
        result: &NewPredictionResult,
    ) -> Result<PredictionResultRecord, AppError> {
        sqlx::query(
            "INSERT INTO prediction_results
                (id, prediction_run_id, metric_code, predicted_value, lower_bound, upper_bound,
                 confidence_level, scenario_type, probability, unit, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&result.id)
        .bind(&result.prediction_run_id)
        .bind(&result.metric_code)
        .bind(result.predicted_value)
        .bind(result.lower_bound)
        .bind(result.upper_bound)
        .bind(result.confidence_level)
        .bind(result.scenario_type.as_str())
        .bind(result.probability)
        .bind(&result.unit)
        .bind(&result.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PredictionResultRecord {
            id: result.id.clone(),
            prediction_run_id: result.prediction_run_id.clone(),
            metric_code: result.metric_code.clone(),
            predicted_value: result.predicted_value,
            lower_bound: result.lower_bound,
            upper_bound: result.upper_bound,
            confidence_level: result.confidence_level,
            scenario_type: result.scenario_type,
            probability: result.probability,
            unit: result.unit.clone(),
            created_at: result.created_at.clone(),
        })
    }

    async fn list_results(&self, run_id: &str) -> Result<Vec<PredictionResultRecord>, AppError> {
        let sql = format!(
            "SELECT {RESULT_COLUMNS} FROM prediction_results
             WHERE prediction_run_id = ? ORDER BY metric_code ASC, scenario_type ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(run_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_result).collect()
    }

    async fn create_snapshot(
        &self,
        snapshot: &NewFeatureSnapshot,
    ) -> Result<FeatureSnapshotRecord, AppError> {
        sqlx::query(
            "INSERT INTO prediction_feature_snapshots
                (id, prediction_run_id, feature_schema_version, feature_values_json,
                 source_summary_json, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&snapshot.id)
        .bind(&snapshot.prediction_run_id)
        .bind(&snapshot.feature_schema_version)
        .bind(&snapshot.feature_values_json)
        .bind(&snapshot.source_summary_json)
        .bind(&snapshot.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(FeatureSnapshotRecord {
            id: snapshot.id.clone(),
            prediction_run_id: snapshot.prediction_run_id.clone(),
            feature_schema_version: snapshot.feature_schema_version.clone(),
            feature_values_json: snapshot.feature_values_json.clone(),
            source_summary_json: snapshot.source_summary_json.clone(),
            created_at: snapshot.created_at.clone(),
        })
    }

    async fn find_snapshot(&self, id: &str) -> Result<Option<FeatureSnapshotRecord>, AppError> {
        let sql =
            format!("SELECT {SNAPSHOT_COLUMNS} FROM prediction_feature_snapshots WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_snapshot(&r)).transpose()
    }

    async fn list_errors(&self, run_id: &str) -> Result<Vec<PredictionErrorRecord>, AppError> {
        let sql = format!(
            "SELECT {ERROR_COLUMNS} FROM prediction_errors
             WHERE prediction_run_id = ? ORDER BY calculated_at DESC, id DESC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(run_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_error).collect()
    }

    async fn find_error(
        &self,
        run_id: &str,
        metric_code: &str,
    ) -> Result<Option<PredictionErrorRecord>, AppError> {
        let sql = format!(
            "SELECT {ERROR_COLUMNS} FROM prediction_errors
             WHERE prediction_run_id = ? AND metric_code = ?"
        );
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(run_id)
            .bind(metric_code)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_error(&r)).transpose()
    }

    async fn upsert_error(
        &self,
        error: &PredictionErrorRecord,
    ) -> Result<PredictionErrorRecord, AppError> {
        sqlx::query(
            "INSERT INTO prediction_errors
                (id, prediction_run_id, actual_observation_id, metric_code, absolute_error,
                 relative_error, interval_covered, calculated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (prediction_run_id, metric_code) DO UPDATE SET
                actual_observation_id = excluded.actual_observation_id,
                absolute_error = excluded.absolute_error,
                relative_error = excluded.relative_error,
                interval_covered = excluded.interval_covered,
                calculated_at = excluded.calculated_at",
        )
        .bind(&error.id)
        .bind(&error.prediction_run_id)
        .bind(&error.actual_observation_id)
        .bind(&error.metric_code)
        .bind(error.absolute_error)
        .bind(error.relative_error)
        .bind(error.interval_covered)
        .bind(&error.calculated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(error.clone())
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn corrupt() -> AppError {
    AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate())
}

fn row_to_model(row: &SqliteRow) -> Result<PredictionModelRecord, AppError> {
    let status_code: String = row.try_get("status").map_err(map_sqlx)?;
    let status = PredictionModelStatus::from_code(&status_code).ok_or_else(corrupt)?;
    Ok(PredictionModelRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        model_code: row.try_get("model_code").map_err(map_sqlx)?,
        model_name: row.try_get("model_name").map_err(map_sqlx)?,
        platform_id: row.try_get("platform_id").map_err(map_sqlx)?,
        model_type: row.try_get("model_type").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        status,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_version(row: &SqliteRow) -> Result<PredictionModelVersionRecord, AppError> {
    let status_code: String = row.try_get("version_status").map_err(map_sqlx)?;
    let version_status = PredictionModelStatus::from_code(&status_code).ok_or_else(corrupt)?;
    let algorithm_code: String = row.try_get("algorithm_type").map_err(map_sqlx)?;
    let algorithm_type = AlgorithmType::from_code(&algorithm_code).ok_or_else(corrupt)?;
    Ok(PredictionModelVersionRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        prediction_model_id: row.try_get("prediction_model_id").map_err(map_sqlx)?,
        version_number: row.try_get("version_number").map_err(map_sqlx)?,
        algorithm_type,
        feature_schema_version: row.try_get("feature_schema_version").map_err(map_sqlx)?,
        model_parameters_json: row.try_get("model_parameters_json").map_err(map_sqlx)?,
        training_data_period: row.try_get("training_data_period").map_err(map_sqlx)?,
        validation_method: row.try_get("validation_method").map_err(map_sqlx)?,
        version_status,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_feature(row: &SqliteRow) -> Result<PredictionFeatureRecord, AppError> {
    let group_code: String = row.try_get("feature_group").map_err(map_sqlx)?;
    let feature_group =
        domain::prediction::FeatureGroup::from_code(&group_code).ok_or_else(corrupt)?;
    let type_code: String = row.try_get("data_type").map_err(map_sqlx)?;
    let data_type =
        domain::prediction::FeatureDataType::from_code(&type_code).ok_or_else(corrupt)?;
    Ok(PredictionFeatureRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        feature_code: row.try_get("feature_code").map_err(map_sqlx)?,
        feature_name: row.try_get("feature_name").map_err(map_sqlx)?,
        feature_group,
        data_type,
        description: row.try_get("description").map_err(map_sqlx)?,
        availability_rule: row.try_get("availability_rule").map_err(map_sqlx)?,
    })
}

fn row_to_run(row: &SqliteRow) -> Result<PredictionRunRecord, AppError> {
    let target_code: String = row.try_get("target_type").map_err(map_sqlx)?;
    let target_type = PredictionTargetType::from_code(&target_code).ok_or_else(corrupt)?;
    let status_code: String = row.try_get("prediction_status").map_err(map_sqlx)?;
    let prediction_status = PredictionStatus::from_code(&status_code).ok_or_else(corrupt)?;
    Ok(PredictionRunRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        prediction_model_version_id: row
            .try_get("prediction_model_version_id")
            .map_err(map_sqlx)?,
        target_type,
        target_id: row.try_get("target_id").map_err(map_sqlx)?,
        target_version_id: row.try_get("target_version_id").map_err(map_sqlx)?,
        prediction_time: row.try_get("prediction_time").map_err(map_sqlx)?,
        prediction_horizon: row.try_get("prediction_horizon").map_err(map_sqlx)?,
        platform_id: row.try_get("platform_id").map_err(map_sqlx)?,
        prediction_status,
        data_cutoff_at: row.try_get("data_cutoff_at").map_err(map_sqlx)?,
        feature_snapshot_id: row.try_get("feature_snapshot_id").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_result(row: &SqliteRow) -> Result<PredictionResultRecord, AppError> {
    let scenario_code: String = row.try_get("scenario_type").map_err(map_sqlx)?;
    let scenario_type = ScenarioType::from_code(&scenario_code).ok_or_else(corrupt)?;
    Ok(PredictionResultRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        prediction_run_id: row.try_get("prediction_run_id").map_err(map_sqlx)?,
        metric_code: row.try_get("metric_code").map_err(map_sqlx)?,
        predicted_value: row.try_get("predicted_value").map_err(map_sqlx)?,
        lower_bound: row.try_get("lower_bound").map_err(map_sqlx)?,
        upper_bound: row.try_get("upper_bound").map_err(map_sqlx)?,
        confidence_level: row.try_get("confidence_level").map_err(map_sqlx)?,
        scenario_type,
        probability: row.try_get("probability").map_err(map_sqlx)?,
        unit: row.try_get("unit").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_snapshot(row: &SqliteRow) -> Result<FeatureSnapshotRecord, AppError> {
    Ok(FeatureSnapshotRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        prediction_run_id: row.try_get("prediction_run_id").map_err(map_sqlx)?,
        feature_schema_version: row.try_get("feature_schema_version").map_err(map_sqlx)?,
        feature_values_json: row.try_get("feature_values_json").map_err(map_sqlx)?,
        source_summary_json: row.try_get("source_summary_json").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_error(row: &SqliteRow) -> Result<PredictionErrorRecord, AppError> {
    let covered: Option<i64> = row.try_get("interval_covered").map_err(map_sqlx)?;
    Ok(PredictionErrorRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        prediction_run_id: row.try_get("prediction_run_id").map_err(map_sqlx)?,
        actual_observation_id: row.try_get("actual_observation_id").map_err(map_sqlx)?,
        metric_code: row.try_get("metric_code").map_err(map_sqlx)?,
        absolute_error: row.try_get("absolute_error").map_err(map_sqlx)?,
        relative_error: row.try_get("relative_error").map_err(map_sqlx)?,
        interval_covered: covered.map(|v| v != 0),
        calculated_at: row.try_get("calculated_at").map_err(map_sqlx)?,
    })
}

fn row_to_calibration(row: &SqliteRow) -> Result<ModelCalibrationRecord, AppError> {
    Ok(ModelCalibrationRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        prediction_model_version_id: row
            .try_get("prediction_model_version_id")
            .map_err(map_sqlx)?,
        calibration_period_start: row.try_get("calibration_period_start").map_err(map_sqlx)?,
        calibration_period_end: row.try_get("calibration_period_end").map_err(map_sqlx)?,
        calibration_method: row.try_get("calibration_method").map_err(map_sqlx)?,
        calibration_parameters_json: row
            .try_get("calibration_parameters_json")
            .map_err(map_sqlx)?,
        validation_result_json: row.try_get("validation_result_json").map_err(map_sqlx)?,
        calibration_status: row.try_get("calibration_status").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
