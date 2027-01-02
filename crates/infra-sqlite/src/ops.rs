//! 发布 / 运营域仓储的 SQLite 适配器（实现 `domain::ops` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，适配器把底层约束
//! 错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::ops::{
    AnalyticsReportRecord, AnalyticsReportVersionRecord, CollectionStatus, NewAnalyticsReport,
    NewAnalyticsReportVersion, NewPerformanceMetric, NewPerformanceObservation, NewPublishRecord,
    NewPublishSnapshot, ObservationSourceType, OpsRepository, OpsSummaryStats,
    PerformanceMetricRecord, PerformanceObservationRecord, PublishRecordRecord,
    PublishRecordUpdate, PublishSnapshotRecord, PublishStatus,
};
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const RECORD_COLUMNS: &str = "
    id, project_id, platform_id, creator_account_id, title, caption, cover_asset_id,
    published_at, platform_content_id, content_url, publish_status, created_at, updated_at
";

const SNAPSHOT_COLUMNS: &str = "
    id, publish_record_id, collected_at, observation_window, collection_source,
    source_reference, collection_status, created_at
";

const METRIC_COLUMNS: &str = "
    id, metric_code, metric_name, metric_category, unit, description
";

const OBSERVATION_COLUMNS: &str = "
    id, publish_snapshot_id, metric_id, metric_value, metric_value_text, source_type,
    confidence_note, created_at
";

const REPORT_COLUMNS: &str = "
    id, report_name, creator_account_id, platform_id, period_start, period_end, report_type,
    report_content, created_at
";

const REPORT_VERSION_COLUMNS: &str = "
    id, report_id, version_number, content, created_at
";

/// 发布 / 运营域 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteOpsRepository {
    pool: SqlitePool,
}

impl SqliteOpsRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl OpsRepository for SqliteOpsRepository {
    async fn create_record(
        &self,
        record: &NewPublishRecord,
    ) -> Result<PublishRecordRecord, AppError> {
        sqlx::query(
            "INSERT INTO publish_records
                (id, project_id, platform_id, creator_account_id, title, caption, cover_asset_id,
                 published_at, platform_content_id, content_url, publish_status, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&record.id)
        .bind(&record.project_id)
        .bind(&record.platform_id)
        .bind(&record.creator_account_id)
        .bind(&record.title)
        .bind(&record.caption)
        .bind(&record.cover_asset_id)
        .bind(&record.published_at)
        .bind(&record.platform_content_id)
        .bind(&record.content_url)
        .bind(record.status.as_str())
        .bind(&record.created_at)
        .bind(&record.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PublishRecordRecord {
            id: record.id.clone(),
            project_id: record.project_id.clone(),
            platform_id: record.platform_id.clone(),
            creator_account_id: record.creator_account_id.clone(),
            title: record.title.clone(),
            caption: record.caption.clone(),
            cover_asset_id: record.cover_asset_id.clone(),
            published_at: record.published_at.clone(),
            platform_content_id: record.platform_content_id.clone(),
            content_url: record.content_url.clone(),
            status: record.status,
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
    }

    async fn find_record(&self, id: &str) -> Result<Option<PublishRecordRecord>, AppError> {
        let sql = format!("SELECT {RECORD_COLUMNS} FROM publish_records WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_record(&r)).transpose()
    }

    async fn list_records(
        &self,
        project_id: Option<&str>,
    ) -> Result<Vec<PublishRecordRecord>, AppError> {
        let sql = match project_id {
            Some(_) => format!(
                "SELECT {RECORD_COLUMNS} FROM publish_records
                 WHERE project_id = ? ORDER BY created_at DESC, id DESC"
            ),
            None => format!(
                "SELECT {RECORD_COLUMNS} FROM publish_records
                 ORDER BY created_at DESC, id DESC"
            ),
        };
        let query = sqlx::query(AssertSqlSafe(sql));
        let query = match project_id {
            Some(id) => query.bind(id),
            None => query,
        };
        let rows = query.fetch_all(&self.pool).await.map_err(map_sqlx)?;
        rows.iter().map(row_to_record).collect()
    }

    async fn update_record(
        &self,
        id: &str,
        update: &PublishRecordUpdate,
        updated_at: &str,
    ) -> Result<u32, AppError> {
        let status = update.status.map(PublishStatus::as_str);
        let result = sqlx::query(
            "UPDATE publish_records
             SET title = COALESCE(?, title),
                 caption = COALESCE(?, caption),
                 cover_asset_id = COALESCE(?, cover_asset_id),
                 published_at = COALESCE(?, published_at),
                 platform_content_id = COALESCE(?, platform_content_id),
                 content_url = COALESCE(?, content_url),
                 publish_status = COALESCE(?, publish_status),
                 updated_at = ?
             WHERE id = ?",
        )
        .bind(update.title.as_deref())
        .bind(update.caption.as_deref())
        .bind(update.cover_asset_id.as_deref())
        .bind(update.published_at.as_deref())
        .bind(update.platform_content_id.as_deref())
        .bind(update.content_url.as_deref())
        .bind(status)
        .bind(updated_at)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected() as u32)
    }

    async fn account_belongs_to_platform(
        &self,
        account_id: &str,
        platform_id: &str,
    ) -> Result<bool, AppError> {
        let row: Option<(i64,)> = sqlx::query_as::<_, (i64,)>(
            "SELECT 1 FROM creator_accounts
             WHERE id = ? AND platform_id = ? AND deleted_at IS NULL",
        )
        .bind(account_id)
        .bind(platform_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(row.is_some())
    }

    async fn create_snapshot(
        &self,
        snapshot: &NewPublishSnapshot,
    ) -> Result<PublishSnapshotRecord, AppError> {
        sqlx::query(
            "INSERT INTO publish_snapshots
                (id, publish_record_id, collected_at, observation_window, collection_source,
                 source_reference, collection_status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&snapshot.id)
        .bind(&snapshot.publish_record_id)
        .bind(&snapshot.collected_at)
        .bind(&snapshot.observation_window)
        .bind(&snapshot.collection_source)
        .bind(&snapshot.source_reference)
        .bind(snapshot.status.as_str())
        .bind(&snapshot.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PublishSnapshotRecord {
            id: snapshot.id.clone(),
            publish_record_id: snapshot.publish_record_id.clone(),
            collected_at: snapshot.collected_at.clone(),
            observation_window: snapshot.observation_window.clone(),
            collection_source: snapshot.collection_source.clone(),
            source_reference: snapshot.source_reference.clone(),
            status: snapshot.status,
            created_at: snapshot.created_at.clone(),
        })
    }

    async fn find_snapshot(&self, id: &str) -> Result<Option<PublishSnapshotRecord>, AppError> {
        let sql = format!("SELECT {SNAPSHOT_COLUMNS} FROM publish_snapshots WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_snapshot(&r)).transpose()
    }

    async fn list_snapshots(
        &self,
        publish_record_id: &str,
    ) -> Result<Vec<PublishSnapshotRecord>, AppError> {
        let sql = format!(
            "SELECT {SNAPSHOT_COLUMNS} FROM publish_snapshots
             WHERE publish_record_id = ? ORDER BY collected_at DESC, id DESC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(publish_record_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_snapshot).collect()
    }

    async fn find_metric_by_code(
        &self,
        metric_code: &str,
    ) -> Result<Option<PerformanceMetricRecord>, AppError> {
        let sql = format!("SELECT {METRIC_COLUMNS} FROM performance_metrics WHERE metric_code = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(metric_code)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_metric(&r)).transpose()
    }

    async fn create_metric(
        &self,
        metric: &NewPerformanceMetric,
    ) -> Result<PerformanceMetricRecord, AppError> {
        sqlx::query(
            "INSERT INTO performance_metrics
                (id, metric_code, metric_name, metric_category, unit, description)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&metric.id)
        .bind(&metric.metric_code)
        .bind(&metric.metric_name)
        .bind(&metric.metric_category)
        .bind(&metric.unit)
        .bind(&metric.description)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(PerformanceMetricRecord {
            id: metric.id.clone(),
            metric_code: metric.metric_code.clone(),
            metric_name: metric.metric_name.clone(),
            metric_category: metric.metric_category.clone(),
            unit: metric.unit.clone(),
            description: metric.description.clone(),
        })
    }

    async fn list_metrics(&self) -> Result<Vec<PerformanceMetricRecord>, AppError> {
        let sql =
            format!("SELECT {METRIC_COLUMNS} FROM performance_metrics ORDER BY metric_code ASC");
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_metric).collect()
    }

    async fn create_observation(
        &self,
        observation: &NewPerformanceObservation,
    ) -> Result<PerformanceObservationRecord, AppError> {
        sqlx::query(
            "INSERT INTO performance_observations
                (id, publish_snapshot_id, metric_id, metric_value, metric_value_text,
                 source_type, confidence_note, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&observation.id)
        .bind(&observation.publish_snapshot_id)
        .bind(&observation.metric_id)
        .bind(observation.metric_value)
        .bind(&observation.metric_value_text)
        .bind(observation.source_type.as_str())
        .bind(&observation.confidence_note)
        .bind(&observation.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(row_to_observation_record(observation))
    }

    async fn find_observation(
        &self,
        snapshot_id: &str,
        metric_id: &str,
    ) -> Result<Option<PerformanceObservationRecord>, AppError> {
        let sql = format!(
            "SELECT {OBSERVATION_COLUMNS} FROM performance_observations
             WHERE publish_snapshot_id = ? AND metric_id = ?"
        );
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(snapshot_id)
            .bind(metric_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_observation(&r)).transpose()
    }

    async fn list_observations(
        &self,
        snapshot_id: &str,
    ) -> Result<Vec<PerformanceObservationRecord>, AppError> {
        let sql = format!(
            "SELECT {OBSERVATION_COLUMNS} FROM performance_observations
             WHERE publish_snapshot_id = ? ORDER BY created_at ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(snapshot_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_observation).collect()
    }

    async fn upsert_observation(
        &self,
        observation: &NewPerformanceObservation,
    ) -> Result<PerformanceObservationRecord, AppError> {
        // 幂等：同一快照 + 指标已存在时保留原始观测，不覆盖；返回既有记录。
        sqlx::query(
            "INSERT INTO performance_observations
                (id, publish_snapshot_id, metric_id, metric_value, metric_value_text,
                 source_type, confidence_note, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (publish_snapshot_id, metric_id) DO NOTHING",
        )
        .bind(&observation.id)
        .bind(&observation.publish_snapshot_id)
        .bind(&observation.metric_id)
        .bind(observation.metric_value)
        .bind(&observation.metric_value_text)
        .bind(observation.source_type.as_str())
        .bind(&observation.confidence_note)
        .bind(&observation.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        let existing = self
            .find_observation(&observation.publish_snapshot_id, &observation.metric_id)
            .await?;
        Ok(existing.unwrap_or_else(|| row_to_observation_record(observation)))
    }

    async fn create_report(
        &self,
        report: &NewAnalyticsReport,
    ) -> Result<AnalyticsReportRecord, AppError> {
        sqlx::query(
            "INSERT INTO analytics_reports
                (id, report_name, creator_account_id, platform_id, period_start, period_end,
                 report_type, report_content, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&report.id)
        .bind(&report.report_name)
        .bind(&report.creator_account_id)
        .bind(&report.platform_id)
        .bind(&report.period_start)
        .bind(&report.period_end)
        .bind(&report.report_type)
        .bind(&report.report_content)
        .bind(&report.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(AnalyticsReportRecord {
            id: report.id.clone(),
            report_name: report.report_name.clone(),
            creator_account_id: report.creator_account_id.clone(),
            platform_id: report.platform_id.clone(),
            period_start: report.period_start.clone(),
            period_end: report.period_end.clone(),
            report_type: report.report_type.clone(),
            report_content: report.report_content.clone(),
            created_at: report.created_at.clone(),
        })
    }

    async fn find_report(&self, id: &str) -> Result<Option<AnalyticsReportRecord>, AppError> {
        let sql = format!("SELECT {REPORT_COLUMNS} FROM analytics_reports WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_report(&r)).transpose()
    }

    async fn list_reports(
        &self,
        creator_account_id: Option<&str>,
    ) -> Result<Vec<AnalyticsReportRecord>, AppError> {
        let sql = match creator_account_id {
            Some(_) => format!(
                "SELECT {REPORT_COLUMNS} FROM analytics_reports
                 WHERE creator_account_id = ? ORDER BY created_at DESC, id DESC"
            ),
            None => format!(
                "SELECT {REPORT_COLUMNS} FROM analytics_reports
                 ORDER BY created_at DESC, id DESC"
            ),
        };
        let query = sqlx::query(AssertSqlSafe(sql));
        let query = match creator_account_id {
            Some(id) => query.bind(id),
            None => query,
        };
        let rows = query.fetch_all(&self.pool).await.map_err(map_sqlx)?;
        rows.iter().map(row_to_report).collect()
    }

    async fn add_report_version(
        &self,
        version: &NewAnalyticsReportVersion,
    ) -> Result<AnalyticsReportVersionRecord, AppError> {
        sqlx::query(
            "INSERT INTO analytics_report_versions
                (id, report_id, version_number, content, created_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&version.id)
        .bind(&version.report_id)
        .bind(version.version_number)
        .bind(&version.content)
        .bind(&version.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(AnalyticsReportVersionRecord {
            id: version.id.clone(),
            report_id: version.report_id.clone(),
            version_number: version.version_number,
            content: version.content.clone(),
            created_at: version.created_at.clone(),
        })
    }

    async fn list_report_versions(
        &self,
        report_id: &str,
    ) -> Result<Vec<AnalyticsReportVersionRecord>, AppError> {
        let sql = format!(
            "SELECT {REPORT_VERSION_COLUMNS} FROM analytics_report_versions
             WHERE report_id = ? ORDER BY version_number ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(report_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_report_version).collect()
    }

    async fn summary(&self, project_id: Option<&str>) -> Result<OpsSummaryStats, AppError> {
        let record_sql = match project_id {
            Some(_) => "SELECT COUNT(*) FROM publish_records WHERE project_id = ?",
            None => "SELECT COUNT(*) FROM publish_records",
        };
        let record_query = sqlx::query_as::<_, (i64,)>(AssertSqlSafe(record_sql));
        let record_query = match project_id {
            Some(id) => record_query.bind(id),
            None => record_query,
        };
        let record_count: (i64,) = record_query.fetch_one(&self.pool).await.map_err(map_sqlx)?;

        let snapshot_sql = match project_id {
            Some(_) => {
                "SELECT COUNT(*) FROM publish_snapshots s
                 JOIN publish_records r ON r.id = s.publish_record_id
                 WHERE r.project_id = ?"
            }
            None => "SELECT COUNT(*) FROM publish_snapshots",
        };
        let snapshot_query = sqlx::query_as::<_, (i64,)>(AssertSqlSafe(snapshot_sql));
        let snapshot_query = match project_id {
            Some(id) => snapshot_query.bind(id),
            None => snapshot_query,
        };
        let snapshot_count: (i64,) = snapshot_query
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let observation_sql = match project_id {
            Some(_) => {
                "SELECT COUNT(*) FROM performance_observations o
             JOIN publish_snapshots s ON s.id = o.publish_snapshot_id
             JOIN publish_records r ON r.id = s.publish_record_id
             WHERE r.project_id = ?"
            }
            None => "SELECT COUNT(*) FROM performance_observations",
        };
        let observation_query = sqlx::query_as::<_, (i64,)>(AssertSqlSafe(observation_sql));
        let observation_query = match project_id {
            Some(id) => observation_query.bind(id),
            None => observation_query,
        };
        let observation_count: (i64,) = observation_query
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let latest_sql = match project_id {
            Some(_) => {
                "SELECT MAX(s.collected_at) FROM publish_snapshots s
             JOIN publish_records r ON r.id = s.publish_record_id
             WHERE r.project_id = ?"
            }
            None => "SELECT MAX(collected_at) FROM publish_snapshots",
        };
        let latest_query = sqlx::query_as::<_, (Option<String>,)>(AssertSqlSafe(latest_sql));
        let latest_query = match project_id {
            Some(id) => latest_query.bind(id),
            None => latest_query,
        };
        let latest_collected_at: (Option<String>,) =
            latest_query.fetch_one(&self.pool).await.map_err(map_sqlx)?;

        Ok(OpsSummaryStats {
            record_count: record_count.0,
            snapshot_count: snapshot_count.0,
            observation_count: observation_count.0,
            latest_collected_at: latest_collected_at.0,
        })
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn corrupt() -> AppError {
    AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate())
}

fn row_to_record(row: &SqliteRow) -> Result<PublishRecordRecord, AppError> {
    let status_code: String = row.try_get("publish_status").map_err(map_sqlx)?;
    let status = PublishStatus::from_code(&status_code).ok_or_else(corrupt)?;
    Ok(PublishRecordRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        platform_id: row.try_get("platform_id").map_err(map_sqlx)?,
        creator_account_id: row.try_get("creator_account_id").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        caption: row.try_get("caption").map_err(map_sqlx)?,
        cover_asset_id: row.try_get("cover_asset_id").map_err(map_sqlx)?,
        published_at: row.try_get("published_at").map_err(map_sqlx)?,
        platform_content_id: row.try_get("platform_content_id").map_err(map_sqlx)?,
        content_url: row.try_get("content_url").map_err(map_sqlx)?,
        status,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_snapshot(row: &SqliteRow) -> Result<PublishSnapshotRecord, AppError> {
    let status_code: String = row.try_get("collection_status").map_err(map_sqlx)?;
    let status = CollectionStatus::from_code(&status_code).ok_or_else(corrupt)?;
    Ok(PublishSnapshotRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        publish_record_id: row.try_get("publish_record_id").map_err(map_sqlx)?,
        collected_at: row.try_get("collected_at").map_err(map_sqlx)?,
        observation_window: row.try_get("observation_window").map_err(map_sqlx)?,
        collection_source: row.try_get("collection_source").map_err(map_sqlx)?,
        source_reference: row.try_get("source_reference").map_err(map_sqlx)?,
        status,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_metric(row: &SqliteRow) -> Result<PerformanceMetricRecord, AppError> {
    Ok(PerformanceMetricRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        metric_code: row.try_get("metric_code").map_err(map_sqlx)?,
        metric_name: row.try_get("metric_name").map_err(map_sqlx)?,
        metric_category: row.try_get("metric_category").map_err(map_sqlx)?,
        unit: row.try_get("unit").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
    })
}

fn row_to_observation_record(
    observation: &NewPerformanceObservation,
) -> PerformanceObservationRecord {
    PerformanceObservationRecord {
        id: observation.id.clone(),
        publish_snapshot_id: observation.publish_snapshot_id.clone(),
        metric_id: observation.metric_id.clone(),
        metric_value: observation.metric_value,
        metric_value_text: observation.metric_value_text.clone(),
        source_type: observation.source_type,
        confidence_note: observation.confidence_note.clone(),
        created_at: observation.created_at.clone(),
    }
}

fn row_to_observation(row: &SqliteRow) -> Result<PerformanceObservationRecord, AppError> {
    let source_code: String = row.try_get("source_type").map_err(map_sqlx)?;
    let source_type = ObservationSourceType::from_code(&source_code).ok_or_else(corrupt)?;
    Ok(PerformanceObservationRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        publish_snapshot_id: row.try_get("publish_snapshot_id").map_err(map_sqlx)?,
        metric_id: row.try_get("metric_id").map_err(map_sqlx)?,
        metric_value: row.try_get("metric_value").map_err(map_sqlx)?,
        metric_value_text: row.try_get("metric_value_text").map_err(map_sqlx)?,
        source_type,
        confidence_note: row.try_get("confidence_note").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_report(row: &SqliteRow) -> Result<AnalyticsReportRecord, AppError> {
    Ok(AnalyticsReportRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        report_name: row.try_get("report_name").map_err(map_sqlx)?,
        creator_account_id: row.try_get("creator_account_id").map_err(map_sqlx)?,
        platform_id: row.try_get("platform_id").map_err(map_sqlx)?,
        period_start: row.try_get("period_start").map_err(map_sqlx)?,
        period_end: row.try_get("period_end").map_err(map_sqlx)?,
        report_type: row.try_get("report_type").map_err(map_sqlx)?,
        report_content: row.try_get("report_content").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_report_version(row: &SqliteRow) -> Result<AnalyticsReportVersionRecord, AppError> {
    Ok(AnalyticsReportVersionRecord {
        id: row.try_get("id").map_err(map_sqlx)?,
        report_id: row.try_get("report_id").map_err(map_sqlx)?,
        version_number: row.try_get("version_number").map_err(map_sqlx)?,
        content: row.try_get("content").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
