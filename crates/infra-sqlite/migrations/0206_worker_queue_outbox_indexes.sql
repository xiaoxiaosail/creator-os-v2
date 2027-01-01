-- 0206: 后台任务队列领取与 Outbox 派发补充索引。
-- 口径：docs/06 §9.2（队列 + 状态领取索引）、docs/10 §6.3 队列划分；
--       号段 W3 0200–0299。本迁移只补索引，不改已合并表结构。

CREATE INDEX IF NOT EXISTS idx_background_jobs_queue_status
    ON background_jobs (queue_name, job_status);

CREATE INDEX IF NOT EXISTS idx_outbox_events_status_attempt
    ON outbox_events (event_status, attempt_count);
