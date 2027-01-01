//! Outbox 事件仓储的 SQLite 适配器（docs/10 §7、docs/04 V1.2.13）。

use std::future::Future;

use domain::repository::{NewOutboxEvent, OutboxEventRecord, OutboxRepository};
use domain::status::OutboxEventStatus;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct OutboxRow {
    id: String,
    aggregate_type: String,
    aggregate_id: String,
    event_type: String,
    event_version: i32,
    payload_json: String,
    event_status: String,
    created_at: String,
    published_at: Option<String>,
    attempt_count: i32,
    last_error: Option<String>,
}

impl TryFrom<OutboxRow> for OutboxEventRecord {
    type Error = AppError;

    fn try_from(row: OutboxRow) -> Result<Self, Self::Error> {
        let status = OutboxEventStatus::from_code(&row.event_status).ok_or_else(|| {
            AppError::new(
                ErrorCode::INVALID_STATE,
                format!("unknown outbox event status: {}", row.event_status),
                None,
                TraceId::generate(),
            )
        })?;
        Ok(Self {
            id: row.id,
            aggregate_type: row.aggregate_type,
            aggregate_id: row.aggregate_id,
            event_type: row.event_type,
            event_version: row.event_version,
            payload_json: row.payload_json,
            status,
            created_at: row.created_at,
            published_at: row.published_at,
            attempt_count: row.attempt_count,
            last_error: row.last_error,
        })
    }
}

/// [`OutboxRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteOutboxRepository {
    pool: Pool<Sqlite>,
}

impl SqliteOutboxRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl OutboxRepository for SqliteOutboxRepository {
    fn create(
        &self,
        new: NewOutboxEvent,
    ) -> impl Future<Output = Result<OutboxEventRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let row = sqlx::query_as::<_, OutboxRow>(
                r#"
                INSERT INTO outbox_events (
                    id, aggregate_type, aggregate_id, event_type, event_version,
                    payload_json, event_status
                ) VALUES (?, ?, ?, ?, ?, ?, 'pending')
                RETURNING *
                "#,
            )
            .bind(new.id)
            .bind(new.aggregate_type)
            .bind(new.aggregate_id)
            .bind(new.event_type)
            .bind(new.event_version)
            .bind(new.payload_json)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.try_into()
        }
    }

    fn claim_pending(
        &self,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<OutboxEventRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let rows = sqlx::query_as::<_, OutboxRow>(
                r#"
                SELECT * FROM outbox_events
                WHERE event_status = 'pending'
                ORDER BY created_at ASC
                LIMIT ?
                "#,
            )
            .bind(i64::from(limit))
            .fetch_all(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn mark_published(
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
                UPDATE outbox_events
                SET event_status = 'published',
                    published_at = ?,
                    last_error = NULL
                WHERE id = ?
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

    fn mark_failed(
        &self,
        id: &str,
        error: &str,
        retryable: bool,
        now: &str,
        max_attempts: u32,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let error = error.to_owned();
        let _now = now.to_owned();
        async move {
            let current =
                sqlx::query_as::<_, OutboxRow>("SELECT * FROM outbox_events WHERE id = ?")
                    .bind(&id)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|e| AppError::from(SqliteError::Access(e)))?
                    .ok_or_else(|| {
                        AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate())
                    })?;

            let next_attempt = current.attempt_count + 1;
            let terminal =
                !retryable || next_attempt >= i32::try_from(max_attempts).unwrap_or(i32::MAX);
            let next_status = if terminal { "failed" } else { "pending" };

            let result = sqlx::query(
                r#"
                UPDATE outbox_events
                SET event_status = ?,
                    attempt_count = ?,
                    last_error = ?
                WHERE id = ?
                "#,
            )
            .bind(next_status)
            .bind(next_attempt)
            .bind(&error)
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
}
