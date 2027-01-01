//! 幂等键仓储的 SQLite 适配器（docs/04 V1.2.8、V1.2.10）。
//!
//! `UNIQUE(scope, idempotency_key)` 由数据库约束兜底；同键异哈希一律判冲突，
//! 不得复用旧请求结果。

use std::future::Future;

use domain::repository::{IdempotencyOutcome, IdempotencyRecord, IdempotencyRepository};
use domain::status::IdempotencyStatus;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::error::SqliteError;

#[derive(Debug, sqlx::FromRow)]
struct IdemRow {
    id: String,
    scope: String,
    idempotency_key: String,
    request_hash: String,
    response_reference: Option<String>,
    operation_status: String,
    expires_at: Option<String>,
    created_at: String,
}

impl TryFrom<IdemRow> for IdempotencyRecord {
    type Error = AppError;

    fn try_from(row: IdemRow) -> Result<Self, Self::Error> {
        let operation_status =
            IdempotencyStatus::from_code(&row.operation_status).ok_or_else(|| {
                AppError::new(
                    ErrorCode::INVALID_STATE,
                    format!("unknown idempotency status: {}", row.operation_status),
                    None,
                    TraceId::generate(),
                )
            })?;
        Ok(Self {
            id: row.id,
            scope: row.scope,
            idempotency_key: row.idempotency_key,
            request_hash: row.request_hash,
            response_reference: row.response_reference,
            operation_status,
            expires_at: row.expires_at,
            created_at: row.created_at,
        })
    }
}

/// [`IdempotencyRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteIdempotencyRepository {
    pool: Pool<Sqlite>,
}

impl SqliteIdempotencyRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl IdempotencyRepository for SqliteIdempotencyRepository {
    fn register(
        &self,
        scope: &str,
        key: &str,
        request_hash: &str,
        expires_at: Option<&str>,
    ) -> impl Future<Output = Result<IdempotencyOutcome, AppError>> + Send {
        let pool = self.pool.clone();
        let scope = scope.to_owned();
        let key = key.to_owned();
        let request_hash = request_hash.to_owned();
        let expires_at = expires_at.map(|v| v.to_owned());
        async move {
            let existing = sqlx::query_as::<_, IdemRow>(
                "SELECT * FROM idempotency_keys WHERE scope = ? AND idempotency_key = ?",
            )
            .bind(&scope)
            .bind(&key)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            if let Some(row) = existing {
                let record: IdempotencyRecord = row.try_into()?;
                return Ok(if record.request_hash == request_hash {
                    IdempotencyOutcome::Replayed(record)
                } else {
                    IdempotencyOutcome::Conflict
                });
            }

            let row = sqlx::query_as::<_, IdemRow>(
                r#"
                INSERT INTO idempotency_keys (
                    id, scope, idempotency_key, request_hash, operation_status, expires_at
                ) VALUES (?, ?, ?, ?, 'in_progress', ?)
                RETURNING *
                "#,
            )
            .bind(new_uuid())
            .bind(&scope)
            .bind(&key)
            .bind(&request_hash)
            .bind(expires_at)
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            Ok(IdempotencyOutcome::Fresh(row.try_into()?))
        }
    }

    fn complete(
        &self,
        id: &str,
        response_reference: Option<&str>,
        status: IdempotencyStatus,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let response_reference = response_reference.map(|v| v.to_owned());
        async move {
            let result = sqlx::query(
                r#"
                UPDATE idempotency_keys
                SET operation_status = ?, response_reference = ?
                WHERE id = ?
                "#,
            )
            .bind(status.as_str())
            .bind(response_reference)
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

    fn find(
        &self,
        scope: &str,
        key: &str,
    ) -> impl Future<Output = Result<Option<IdempotencyRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let scope = scope.to_owned();
        let key = key.to_owned();
        async move {
            let row = sqlx::query_as::<_, IdemRow>(
                "SELECT * FROM idempotency_keys WHERE scope = ? AND idempotency_key = ?",
            )
            .bind(&scope)
            .bind(&key)
            .fetch_optional(&pool)
            .await
            .map_err(|e| AppError::from(SqliteError::Access(e)))?;

            row.map(TryInto::try_into).transpose()
        }
    }
}
