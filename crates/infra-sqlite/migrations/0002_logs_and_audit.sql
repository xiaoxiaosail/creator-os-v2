-- 0002: 系统日志表与操作审计表。
-- 口径：docs/04 §5.14（system_logs / audit_logs）、V1.2.8（audit_logs 增补字段）、
--       V1.2.11（system_logs、audit_logs 建议索引）。
-- 审计表原则上只追加、不允许普通用户修改或删除；该约束由应用层保证（V1.2.8）。

CREATE TABLE IF NOT EXISTS system_logs (
    id TEXT PRIMARY KEY NOT NULL,
    log_level TEXT NOT NULL CHECK (log_level IN ('trace', 'debug', 'info', 'warn', 'error')),
    module_name TEXT NOT NULL,
    event_code TEXT NOT NULL,
    message TEXT NOT NULL,
    context_json TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_system_logs_level_created
    ON system_logs (log_level, created_at DESC);

CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY NOT NULL,
    actor_type TEXT NOT NULL CHECK (actor_type IN ('user', 'system', 'ai')),
    actor_id TEXT,
    action_type TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    resource_id TEXT,
    before_snapshot_json TEXT,
    after_snapshot_json TEXT,
    operation_status TEXT NOT NULL CHECK (operation_status IN ('success', 'failure', 'denied')),
    correlation_id TEXT,
    request_id TEXT,
    actor_source TEXT,
    reason TEXT,
    result_code TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_resource
    ON audit_logs (resource_type, resource_id, created_at DESC);
