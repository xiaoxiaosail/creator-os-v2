//! SQLite adapter for notifications (`notifications`, docs/04 V1.2 §notifications, PRD CORE-004).

use std::sync::Arc;

use sqlx::{Row, SqlitePool};

use domain::port::NotificationRepository;
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::system::NotificationEntry;

use crate::error::SqliteError;

/// Notification repository backed by the SQLite pool.
pub struct SqliteNotificationRepository {
    pool: Arc<SqlitePool>,
}

impl SqliteNotificationRepository {
    pub fn new(pool: Arc<SqlitePool>) -> Self {
        Self { pool }
    }
}

impl NotificationRepository for SqliteNotificationRepository {
    async fn list(
        &self,
        only_unread: bool,
        page: &ValidatedPage,
    ) -> Result<PageResult<NotificationEntry>, AppError> {
        let count_sql = if only_unread {
            "SELECT COUNT(*) FROM notifications WHERE read_at IS NULL"
        } else {
            "SELECT COUNT(*) FROM notifications"
        };
        let total: i64 = sqlx::query_scalar(count_sql)
            .fetch_one(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let select_sql = if only_unread {
            "SELECT id, notification_type, title, body, related_object_type, related_object_id,
                    read_at, created_at
             FROM notifications
             WHERE read_at IS NULL
             ORDER BY created_at DESC, id DESC
             LIMIT ? OFFSET ?"
        } else {
            "SELECT id, notification_type, title, body, related_object_type, related_object_id,
                    read_at, created_at
             FROM notifications
             ORDER BY created_at DESC, id DESC
             LIMIT ? OFFSET ?"
        };
        let offset = ((page.page - 1) * page.page_size) as i64;
        let rows = sqlx::query(select_sql)
            .bind(page.page_size)
            .bind(offset)
            .fetch_all(&*self.pool)
            .await
            .map_err(SqliteError::Access)?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(NotificationEntry {
                id: row.try_get("id").map_err(SqliteError::Access)?,
                notification_type: row
                    .try_get("notification_type")
                    .map_err(SqliteError::Access)?,
                title: row.try_get("title").map_err(SqliteError::Access)?,
                body: row.try_get("body").map_err(SqliteError::Access)?,
                related_object_type: row
                    .try_get("related_object_type")
                    .map_err(SqliteError::Access)?,
                related_object_id: row
                    .try_get("related_object_id")
                    .map_err(SqliteError::Access)?,
                read_at: row.try_get("read_at").map_err(SqliteError::Access)?,
                created_at: row.try_get("created_at").map_err(SqliteError::Access)?,
            });
        }

        Ok(PageResult {
            items,
            total: total as u32,
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn mark_read(&self, id: &str) -> Result<(), AppError> {
        let affected = sqlx::query(
            "UPDATE notifications SET read_at = CURRENT_TIMESTAMP
             WHERE id = ? AND read_at IS NULL",
        )
        .bind(id)
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?
        .rows_affected();

        if affected == 0 {
            let exists: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM notifications WHERE id = ?")
                .bind(id)
                .fetch_optional(&*self.pool)
                .await
                .map_err(SqliteError::Access)?;
            if exists.is_none() {
                return Err(AppError::from_code(
                    ErrorCode::NOT_FOUND,
                    shared::trace::TraceId::generate(),
                ));
            }
        }
        Ok(())
    }

    async fn mark_all_read(&self) -> Result<u32, AppError> {
        let affected = sqlx::query(
            "UPDATE notifications SET read_at = CURRENT_TIMESTAMP WHERE read_at IS NULL",
        )
        .execute(&*self.pool)
        .await
        .map_err(SqliteError::Access)?
        .rows_affected();
        Ok(affected as u32)
    }

    async fn unread_count(&self) -> Result<u32, AppError> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM notifications WHERE read_at IS NULL")
                .fetch_one(&*self.pool)
                .await
                .map_err(SqliteError::Access)?;
        Ok(count as u32)
    }
}
