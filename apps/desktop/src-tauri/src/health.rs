//! 健康检查服务与 `app_health_get` 载荷（W1-06；docs/02 SYS-003、docs/06 §13.4、
//! docs/17 §5.1）。
//!
//! 口径：固定返回 5 项 db / nas / background_jobs / mcp / ai_provider；
//! P0 仅 db 真实探测（迁移 head 查询），其余四项返回 `disabled` 并附原因，
//! 不把未实现检查项伪装成健康（任务卡非目标）。DTO 定义在组合根侧，
//! 与 P0 脚手架 `PongPayload` 同口径；不改动冻结 `shared` 契约。

use serde::{Deserialize, Serialize};
use shared::error::AppError;
use shared::time::current_timestamp_iso;
use specta::Type;
use sqlx::SqlitePool;
use std::sync::Arc;
use std::time::Instant;

/// 健康项状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HealthItemStatus {
    Healthy,
    Degraded,
    Unreachable,
    Disabled,
}

/// 单个健康检查项。`detail` 只携带归一化摘要，不含 SQL、路径或凭据
/// （W10-N-04 口径）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct HealthItem {
    /// 检查项标识：`db` / `nas` / `background_jobs` / `mcp` / `ai_provider`。
    pub name: String,
    pub status: HealthItemStatus,
    pub detail: Option<String>,
    /// 仅真实探测项携带；disabled 项为 `None`。
    pub latency_ms: Option<u32>,
}

/// `app_health_get` 返回载荷（docs/17 §5.1：5 项健康摘要）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct HealthPayload {
    /// 快照生成时间（UTC ISO-8601）。
    pub checked_at: String,
    /// 固定 5 项，顺序与 docs/17 §5.1 一致。
    pub items: Vec<HealthItem>,
}

/// 未接入检查项的固定原因（不伪造成功）。
const NAS_REASON: &str = "NAS/存储根在线检测未接入（P0 范围外，素材域卡落地后启用）";
const JOBS_REASON: &str = "后台任务 Worker 心跳检测未接入（worker 卡落地后启用）";
const MCP_REASON: &str = "MCP 服务状态检测未接入（P0 MCP HTTP 默认关闭，docs/06 §17.2）";
const AI_REASON: &str = "AI Provider 健康检查未接入；P0 不外呼真实 Provider（docs/02 AI-008）";

/// 健康检查服务：由组合根在连接池与迁移就绪后装配（`lib.rs` setup）。
pub struct HealthService {
    pool: Arc<SqlitePool>,
}

impl HealthService {
    /// 以系统数据库连接池构造。
    pub fn new(pool: Arc<SqlitePool>) -> Self {
        Self { pool }
    }

    /// 生成健康快照：仅 db 真实探测，其余按 disabled 返回并附原因。
    pub async fn snapshot(&self) -> Result<HealthPayload, AppError> {
        let started = Instant::now();
        let (db_status, db_detail) = self.probe_db().await;
        let db_latency = Some(u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX));
        let items = self.build_items(db_status, db_detail, db_latency);
        Ok(HealthPayload {
            checked_at: current_timestamp_iso(),
            items,
        })
    }

    /// 组装固定 5 项；顺序与 docs/17 §5.1 一致。
    fn build_items(
        &self,
        db_status: HealthItemStatus,
        db_detail: Option<String>,
        db_latency: Option<u32>,
    ) -> Vec<HealthItem> {
        let disabled = |name: &str, reason: &str| HealthItem {
            name: name.to_owned(),
            status: HealthItemStatus::Disabled,
            detail: Some(reason.to_owned()),
            latency_ms: None,
        };
        vec![
            HealthItem {
                name: "db".to_owned(),
                status: db_status,
                detail: db_detail,
                latency_ms: db_latency,
            },
            disabled("nas", NAS_REASON),
            disabled("background_jobs", JOBS_REASON),
            disabled("mcp", MCP_REASON),
            disabled("ai_provider", AI_REASON),
        ]
    }

    /// db 项真实探测：查询已成功应用的迁移 head；失败归一化为
    /// Unreachable，不带 SQL/路径细节（W10-N-04 口径）。
    async fn probe_db(&self) -> (HealthItemStatus, Option<String>) {
        let result: Result<i64, _> = sqlx::query_scalar(
            "SELECT COALESCE(MAX(migration_version), 0) FROM database_migrations \
             WHERE execution_status = 'success'",
        )
        .fetch_one(&*self.pool)
        .await;
        match result {
            Ok(head) => (
                HealthItemStatus::Healthy,
                Some(format!("migration head: {head}")),
            ),
            Err(_) => (
                HealthItemStatus::Unreachable,
                Some("数据库探测失败（归一化错误码见应用日志）".to_owned()),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use infra_sqlite::connection;
    use infra_sqlite::migrations::MigrationRunner;
    use std::path::PathBuf;

    fn temp_db_path() -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "creator-os-w1-06-health-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        ));
        path
    }

    fn cleanup(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm"] {
            let mut file = path.to_path_buf();
            file.set_extension(format!("db{suffix}"));
            let _ = std::fs::remove_file(file);
        }
    }

    async fn migrated_pool(path: &std::path::Path) -> SqlitePool {
        let pool = connection::connect(path).await.expect("open temp db");
        MigrationRunner::new("0.0.0-test")
            .run(&pool)
            .await
            .expect("apply migrations");
        pool
    }

    /// 迁移后的库：db 项 Healthy 且带迁移 head；其余 4 项 disabled 附原因。
    #[test]
    fn snapshot_reports_db_healthy_and_other_items_disabled() {
        let path = temp_db_path();
        let payload = tauri::async_runtime::block_on(async {
            let pool = migrated_pool(&path).await;
            HealthService::new(std::sync::Arc::new(pool))
                .snapshot()
                .await
                .expect("snapshot")
        });
        assert_eq!(payload.items.len(), 5);
        let names: Vec<&str> = payload.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["db", "nas", "background_jobs", "mcp", "ai_provider"]
        );

        let db = &payload.items[0];
        assert_eq!(db.status, HealthItemStatus::Healthy);
        assert!(db.detail.as_deref().unwrap().contains("migration head:"));
        assert!(db.latency_ms.is_some());

        for item in &payload.items[1..] {
            assert_eq!(
                item.status,
                HealthItemStatus::Disabled,
                "item {}",
                item.name
            );
            assert!(item.detail.as_deref().unwrap_or("").contains("未接入"));
            assert!(item.latency_ms.is_none());
        }
        assert!(!payload.checked_at.is_empty());
        cleanup(&path);
    }

    /// 未迁移的空库：db 项真实探测失败归一化为 Unreachable，不伪造成功。
    #[test]
    fn snapshot_on_unmigrated_db_reports_db_unreachable() {
        let path = temp_db_path();
        let payload = tauri::async_runtime::block_on(async {
            let pool = connection::connect(&path).await.expect("open empty db");
            HealthService::new(std::sync::Arc::new(pool))
                .snapshot()
                .await
                .expect("snapshot")
        });
        let db = &payload.items[0];
        assert_eq!(db.status, HealthItemStatus::Unreachable);
        assert_eq!(db.name, "db");
        cleanup(&path);
    }
}
