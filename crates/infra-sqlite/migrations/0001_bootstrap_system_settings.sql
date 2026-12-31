-- 0001: 迁移记录表与系统配置表。
-- 口径：docs/04 §5.14（system_settings / database_migrations）、
--       V1.2.8（database_migrations 增补字段）、V1.2.10（UNIQUE(migration_version)、checksum 必填）。

CREATE TABLE IF NOT EXISTS database_migrations (
    id TEXT PRIMARY KEY NOT NULL,
    migration_version INTEGER NOT NULL UNIQUE,
    migration_name TEXT NOT NULL,
    checksum TEXT NOT NULL,
    applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    execution_status TEXT NOT NULL CHECK (execution_status IN ('success', 'failed')),
    execution_duration_ms INTEGER NOT NULL DEFAULT 0 CHECK (execution_duration_ms >= 0),
    error_code TEXT,
    error_message TEXT,
    app_version TEXT NOT NULL,
    database_engine TEXT NOT NULL,
    CHECK (length(checksum) > 0)
);

CREATE INDEX IF NOT EXISTS idx_database_migrations_applied_at
    ON database_migrations (applied_at);

CREATE TABLE IF NOT EXISTS system_settings (
    id TEXT PRIMARY KEY NOT NULL,
    setting_key TEXT NOT NULL UNIQUE,
    setting_value_json TEXT NOT NULL,
    schema_version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(setting_key) > 0)
);
