//! 后台任务仓储的 SQLite 适配器（docs/10 §6.1–6.3、docs/06 §9.2）。
//!
//! 领取是单条原子条件更新：`UPDATE ... WHERE id = (SELECT ... FOR CLAIM)`，
//! 保证多 Worker 并发下唯一领取；租约心跳超时后由 [`recover_expired`] 回收重领。
//! 副作用幂等由调用方经 `idempotency_keys` 兜底。

use std::future::Future;

use chrono::{DateTime, Duration, Utc};
use domain::repository::{BackgroundJobRecord, BackgroundJobRepository, NewBackgroundJob};
use domain::status::BackgroundJobStatus;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct JobRow {
    id: String,
    job_code: Option<String>,
    job_type: String,
    queue_name: String,
    idempotency_key: Option<String>,
    job_status: String,
    progress: i32,
    input_json: Option<String>,
    result_json: Option<String>,
    error_message: Option<String>,
    error_code: Option<String>,
    attempt_count: i32,
    max_attempts: i32,
    next_retry_at: Option<String>,
    locked_at: Option<String>,
    locked_by: Option<String>,
    heartbeat_at: Option<String>,
    cancel_requested_at: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    created_at: String,
}

impl TryFrom<JobRow> for BackgroundJobRecord {
    type Error = AppError;

    fn try_from(row: JobRow) -> Result<Self, Self::Error> {
        let status = BackgroundJobStatus::from_code(&row.job_status).ok_or_else(|| {
            AppError::new(
                ErrorCode::INVALID_STATE,
                format!("unknown background job status: {}", row.job_status),
                None,
                TraceId::generate(),
            )
        })?;
        Ok(Self {
            id: row.id,
            job_code: row.job_code.unwrap_or(row.job_type),
            queue_name: row.queue_name,
            idempotency_key: row.idempotency_key,
            status,
            progress: row.progress,
            input_json: row.input_json,
            result_json: row.result_json,
            error_message: row.error_message,
            error_code: row.error_code,
            attempt_count: row.attempt_count,
            max_attempts: row.max_attempts,
            next_retry_at: row.next_retry_at,
            locked_at: row.locked_at,
            locked_by: row.locked_by,
            heartbeat_at: row.heartbeat_at,
            cancel_requested_at: row.cancel_requested_at,
            started_at: row.started_at,
            completed_at: row.completed_at,
            created_at: row.created_at,
        })
    }
}

/// [`BackgroundJobRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteBackgroundJobRepository {
    pool: Pool<Sqlite>,
}

impl SqliteBackgroundJobRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl BackgroundJobRepository for SqliteBackgroundJobRepository {
    fn create(
        &self,
        new: NewBackgroundJob,
    ) -> impl Future<Output = Result<BackgroundJobRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, JobRow>(
                r#"
                INSERT INTO background_jobs (
                    id, job_type, job_code, queue_name, idempotency_key, job_status,
                    progress, input_json, attempt_count, max_attempts
                ) VALUES (?, ?, ?, ?, ?, 'pending', 0, ?, 0, ?)
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.job_code.clone())
            .bind(new.job_code)
            .bind(new.queue_name)
            .bind(new.idempotency_key)
            .bind(new.input_json)
            .bind(new.max_attempts)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn find_by_id(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<BackgroundJobRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, JobRow>("SELECT * FROM background_jobs WHERE id = ?")
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn claim_next(
        &self,
        queue: Option<&str>,
        worker_id: &str,
        now: &str,
    ) -> impl Future<Output = Result<Option<BackgroundJobRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let queue = queue.map(|q| q.to_owned());
        let worker_id = worker_id.to_owned();
        let now = now.to_owned();
        async move {
            let row = sqlx::query_as::<_, JobRow>(
                r#"
                UPDATE background_jobs
                SET job_status = 'running',
                    locked_by = ?,
                    locked_at = ?,
                    heartbeat_at = ?,
                    started_at = COALESCE(started_at, ?),
                    attempt_count = attempt_count + 1
                WHERE id = (
                    SELECT id FROM background_jobs
                    WHERE job_status IN ('pending', 'retry_scheduled')
                      AND (next_retry_at IS NULL OR next_retry_at <= ?)
                      AND cancel_requested_at IS NULL
                      AND (? IS NULL OR queue_name = ?)
                    ORDER BY created_at ASC
                    LIMIT 1
                )
                RETURNING *
                "#,
            )
            .bind(&worker_id)
            .bind(&now)
            .bind(&now)
            .bind(&now)
            .bind(&now)
            .bind(queue.as_deref())
            .bind(queue.as_deref())
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }

    fn heartbeat(
        &self,
        id: &str,
        worker_id: &str,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let worker_id = worker_id.to_owned();
        let now = now.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE background_jobs
                SET heartbeat_at = ?
                WHERE id = ? AND locked_by = ? AND job_status = 'running'
                "#,
            )
            .bind(&now)
            .bind(&id)
            .bind(&worker_id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if result.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }

    fn mark_succeeded(
        &self,
        id: &str,
        result_json: Option<&str>,
        progress: i32,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let result_json = result_json.map(|v| v.to_owned());
        let now = now.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE background_jobs
                SET job_status = 'succeeded',
                    result_json = ?,
                    progress = ?,
                    completed_at = ?,
                    locked_by = NULL,
                    locked_at = NULL,
                    heartbeat_at = NULL
                WHERE id = ? AND job_status = 'running'
                "#,
            )
            .bind(result_json)
            .bind(progress)
            .bind(&now)
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if result.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }

    fn mark_failed(
        &self,
        id: &str,
        error_code: &str,
        error_message: &str,
        retryable: bool,
        retry_after_ms: Option<i64>,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let error_code = error_code.to_owned();
        let error_message = error_message.to_owned();
        let now = now.to_owned();
        async move {
            let current = sqlx::query_as::<_, JobRow>("SELECT * FROM background_jobs WHERE id = ?")
                .bind(&id)
                .fetch_optional(&pool)
                .await
                .map_err(|e| AppError::from(SqliteError::Access(e)))?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))?;
            let current: BackgroundJobRecord = current.try_into()?;

            // 不可重试错误直接落 `failed` 终态，不再受剩余 attempt 数影响；
            // 可重试错误未达上限才进入退避重入队。
            let terminal = !retryable || current.attempt_count >= current.max_attempts;
            let (next_status, next_retry_at, completed_at) = if terminal {
                (BackgroundJobStatus::Failed, None, Some(now.clone()))
            } else {
                let retry_at = retry_after_ms.map(|ms| {
                    let base = DateTime::parse_from_rfc3339(&now)
                        .unwrap_or_else(|_| Utc::now().into())
                        .with_timezone(&Utc);
                    (base + Duration::milliseconds(ms))
                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                });
                let status = if retry_at.is_some() {
                    BackgroundJobStatus::RetryScheduled
                } else {
                    BackgroundJobStatus::Pending
                };
                (status, retry_at, None)
            };

            let result = sqlx::query(
                r#"
                UPDATE background_jobs
                SET job_status = ?,
                    error_code = ?,
                    error_message = ?,
                    next_retry_at = ?,
                    completed_at = ?,
                    locked_by = NULL,
                    locked_at = NULL,
                    heartbeat_at = NULL
                WHERE id = ?
                "#,
            )
            .bind(next_status.as_str())
            .bind(&error_code)
            .bind(&error_message)
            .bind(next_retry_at)
            .bind(completed_at)
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if result.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }

    fn request_cancel(
        &self,
        id: &str,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let now = now.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE background_jobs
                SET cancel_requested_at = ?
                WHERE id = ? AND job_status IN ('pending', 'retry_scheduled', 'running')
                "#,
            )
            .bind(&now)
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if result.rows_affected() == 0 {
                // 终态任务不接受取消；区分不存在与不可取消由调用方按记录判断。
                return Err(AppError::new(
                    ErrorCode::TASK_CANCELLED,
                    "任务当前状态不接受取消",
                    None,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }

    fn mark_cancelled(
        &self,
        id: &str,
        now: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let now = now.to_owned();
        async move {
            let result = sqlx::query(
                r#"
                UPDATE background_jobs
                SET job_status = 'cancelled',
                    completed_at = ?,
                    locked_by = NULL,
                    locked_at = NULL,
                    heartbeat_at = NULL
                WHERE id = ? AND job_status IN ('pending', 'retry_scheduled', 'running')
                "#,
            )
            .bind(&now)
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if result.rows_affected() == 0 {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            Ok(())
        }
    }

    fn recover_expired(
        &self,
        _worker_id: &str,
        lease_timeout_ms: i64,
        now: &str,
    ) -> impl Future<Output = Result<Vec<BackgroundJobRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let cutoff = DateTime::parse_from_rfc3339(now)
                .unwrap_or_else(|_| Utc::now().into())
                .with_timezone(&Utc)
                - Duration::milliseconds(lease_timeout_ms);
            let cutoff = cutoff.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

            let rows = sqlx::query_as::<_, JobRow>(
                r#"
                UPDATE background_jobs
                SET job_status = 'pending',
                    locked_by = NULL,
                    locked_at = NULL,
                    heartbeat_at = NULL,
                    next_retry_at = NULL
                WHERE job_status = 'running' AND heartbeat_at < ?
                RETURNING *
                "#,
            )
            .bind(&cutoff)
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn list(
        &self,
        queue: Option<&str>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<BackgroundJobRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let queue = queue.map(|q| q.to_owned());
        async move {
            let rows = sqlx::query_as::<_, JobRow>(
                r#"
                SELECT * FROM background_jobs
                WHERE (? IS NULL OR queue_name = ?)
                ORDER BY created_at DESC
                LIMIT ?
                "#,
            )
            .bind(queue.as_deref())
            .bind(queue.as_deref())
            .bind(i64::from(limit))
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn retry(
        &self,
        id: &str,
        now: &str,
    ) -> impl Future<Output = Result<BackgroundJobRecord, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let now = now.to_owned();
        async move {
            let existing =
                sqlx::query_as::<_, JobRow>("SELECT * FROM background_jobs WHERE id = ?")
                    .bind(&id)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|e| AppError::from(SqliteError::Access(e)))?
                    .ok_or_else(|| {
                        AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate())
                    })?;
            let existing: BackgroundJobRecord = existing.try_into()?;

            if existing.status != BackgroundJobStatus::Failed {
                return Err(AppError::from_code(
                    ErrorCode::JOB_NOT_RETRYABLE,
                    TraceId::generate(),
                ));
            }

            let row = sqlx::query_as::<_, JobRow>(
                r#"
                UPDATE background_jobs
                SET job_status = 'pending',
                    attempt_count = 0,
                    next_retry_at = NULL,
                    error_code = NULL,
                    error_message = NULL,
                    cancel_requested_at = NULL,
                    locked_by = NULL,
                    locked_at = NULL,
                    heartbeat_at = NULL,
                    completed_at = NULL,
                    started_at = ?
                WHERE id = ?
                RETURNING *
                "#,
            )
            .bind(&now)
            .bind(&id)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }
}
