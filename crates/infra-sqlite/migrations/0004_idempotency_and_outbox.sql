-- 0004: 幂等键表与 Outbox 事件表。
-- 口径：docs/04 V1.2.8（idempotency_keys / outbox_events 字段）、
--       §12.4（幂等机制）、V1.2.13（同事务写入 outbox_events，消费者按 event_id 幂等处理）、
--       V1.2.10（UNIQUE(scope, idempotency_key)）。

CREATE TABLE IF NOT EXISTS idempotency_keys (
    id TEXT PRIMARY KEY NOT NULL,
    scope TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    request_hash TEXT NOT NULL,
    response_reference TEXT,
    operation_status TEXT NOT NULL CHECK (operation_status IN ('in_progress', 'completed', 'conflict', 'failed')),
    expires_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (scope, idempotency_key)
);

CREATE TABLE IF NOT EXISTS outbox_events (
    id TEXT PRIMARY KEY NOT NULL,
    aggregate_type TEXT NOT NULL,
    aggregate_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    event_version INTEGER NOT NULL DEFAULT 1 CHECK (event_version >= 1),
    payload_json TEXT NOT NULL,
    event_status TEXT NOT NULL CHECK (event_status IN ('pending', 'published', 'failed')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    published_at TEXT,
    attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    last_error TEXT
);

CREATE INDEX IF NOT EXISTS idx_outbox_events_status_created
    ON outbox_events (event_status, created_at);
