//! Outbox 事件写入用例服务（docs/10 §7、docs/04 V1.2.13、docs/06 §5.5）。
//!
//! 业务写入与事件在同一事务内落库；本服务只负责把领域事件信封映射为
//! `outbox_events` 记录。事件派发由 `worker` 运行时轮询执行，消费者按
//! `event_id` 幂等处理。

use domain::repository::{NewOutboxEvent, OutboxEventRecord, OutboxRepository};
use shared::error::AppError;
use shared::event::EventEnvelope;

/// Outbox 写入服务。
pub struct OutboxService<Repo> {
    repo: Repo,
}

impl<Repo: OutboxRepository> OutboxService<Repo> {
    pub fn new(repo: Repo) -> Self {
        Self { repo }
    }

    /// 记录一条待派发事件；payload 只承载最小必要字段与 ID 引用。
    pub async fn record(&self, event: EventEnvelope) -> Result<OutboxEventRecord, AppError> {
        let payload_json =
            serde_json::to_string(&event.payload).unwrap_or_else(|_| "null".to_owned());
        self.repo
            .create(NewOutboxEvent {
                id: event.event_id,
                aggregate_type: event.aggregate_type,
                aggregate_id: event.aggregate_id,
                event_type: event.event_type,
                event_version: i32::try_from(event.event_version).unwrap_or(1),
                payload_json,
            })
            .await
    }
}
