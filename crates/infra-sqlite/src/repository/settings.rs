//! SQLite adapter for system settings (`system_settings`, docs/04 §5.14).

use std::sync::Arc;

use sqlx::{Row, SqlitePool};

use domain::port::SystemSettingsRepository;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::id::new_uuid;
use shared::redact::redact_json;
use shared::system::{SettingEntry, SettingUpdateItem};

use crate::error::SqliteError;

/// Settings repository backed by the SQLite pool.
pub struct SqliteSettingsRepository {
    pool: Arc<SqlitePool>,
}

impl SqliteSettingsRepository {
    pub fn new(pool: Arc<SqlitePool>) -> Self {
        Self { pool }
    }
}

impl SystemSettingsRepository for SqliteSettingsRepository {
    async fn list(&self) -> Result<Vec<SettingEntry>, AppError> {
        let rows = sqlx::query(
            "SELECT setting_key, setting_value_json, updated_at
             FROM system_settings
             ORDER BY setting_key ASC",
        )
        .fetch_all(&*self.pool)
        .await
        .map_err(SqliteError::Access)?;

        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            let key: String = row.try_get("setting_key").map_err(SqliteError::Access)?;
            let raw: String = row
                .try_get("setting_value_json")
                .map_err(SqliteError::Access)?;
            let value: serde_json::Value =
                serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
            let updated_at: String = row.try_get("updated_at").map_err(SqliteError::Access)?;
            entries.push(SettingEntry {
                key,
                value: redact_json(&value),
                updated_at,
            });
        }
        Ok(entries)
    }

    async fn update(
        &self,
        items: &[SettingUpdateItem],
        audit: &AuditEntry,
    ) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await.map_err(SqliteError::Access)?;

        for item in items {
            let value = redact_json(&item.value);
            sqlx::query(
                "INSERT INTO system_settings
                    (id, setting_key, setting_value_json, schema_version, updated_at)
                 VALUES (?, ?, ?, 1, CURRENT_TIMESTAMP)
                 ON CONFLICT(setting_key) DO UPDATE SET
                    setting_value_json = excluded.setting_value_json,
                    updated_at = CURRENT_TIMESTAMP",
            )
            .bind(new_uuid())
            .bind(&item.key)
            .bind(value.to_string())
            .execute(&mut *tx)
            .await
            .map_err(SqliteError::Access)?;
        }

        sqlx::query(
            "INSERT INTO audit_logs
                (id, actor_type, actor_id, action_type, resource_type, resource_id,
                 before_snapshot_json, after_snapshot_json, operation_status, correlation_id,
                 request_id, actor_source, reason, result_code, trace_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(new_uuid())
        .bind(audit.actor_type.as_str())
        .bind(audit.actor_id.clone())
        .bind(audit.action_type.as_str())
        .bind(audit.resource_type.as_str())
        .bind(audit.resource_id.clone())
        .bind(audit.before_snapshot.as_ref().map(|v| v.to_string()))
        .bind(audit.after_snapshot.as_ref().map(|v| v.to_string()))
        .bind(audit.operation_status.as_str())
        .bind(audit.correlation_id.clone())
        .bind(audit.request_id.clone())
        .bind(audit.actor_source.clone())
        .bind(audit.reason.clone())
        .bind(audit.result_code.clone())
        .bind(audit.trace_id.as_deref())
        .execute(&mut *tx)
        .await
        .map_err(SqliteError::Access)?;

        tx.commit().await.map_err(SqliteError::Access)?;
        Ok(())
    }
}
