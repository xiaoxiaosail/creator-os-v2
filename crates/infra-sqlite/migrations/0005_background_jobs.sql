-- 0005: 后台任务表。
-- 口径：docs/04 §5.14（background_jobs）、V1.2.8（租约、重试、心跳等增补字段）、
--       V1.2.11（background_jobs(job_status, next_retry_at) 索引）。
-- 约束需支持崩溃后恢复、租约超时回收与重复任务防护。

CREATE TABLE IF NOT EXISTS background_jobs (
    id TEXT PRIMARY KEY NOT NULL,
    job_type TEXT NOT NULL,
    job_status TEXT NOT NULL CHECK (job_status IN ('pending', 'running', 'succeeded', 'failed', 'cancelled', 'retry_scheduled')),
    progress INTEGER NOT NULL DEFAULT 0 CHECK (progress >= 0 AND progress <= 100),
    input_json TEXT,
    result_json TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    started_at TEXT,
    completed_at TEXT,
    job_code TEXT,
    queue_name TEXT NOT NULL DEFAULT 'default',
    idempotency_key TEXT,
    attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    max_attempts INTEGER NOT NULL DEFAULT 3 CHECK (max_attempts >= 1),
    next_retry_at TEXT,
    locked_at TEXT,
    locked_by TEXT,
    heartbeat_at TEXT,
    cancel_requested_at TEXT,
    error_code TEXT
);

CREATE INDEX IF NOT EXISTS idx_background_jobs_status_retry
    ON background_jobs (job_status, next_retry_at);

CREATE INDEX IF NOT EXISTS idx_background_jobs_idempotency
    ON background_jobs (idempotency_key);
