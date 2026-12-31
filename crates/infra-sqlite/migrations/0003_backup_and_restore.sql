-- 0003: 备份记录表与恢复记录表。
-- 口径：docs/04 §5.14（backup_records / restore_records）、
--       V1.2.8（两表增补字段）、V1.2.15（备份 manifest、哈希与校验状态）。

CREATE TABLE IF NOT EXISTS backup_records (
    id TEXT PRIMARY KEY NOT NULL,
    backup_type TEXT NOT NULL,
    backup_location TEXT NOT NULL,
    backup_size INTEGER CHECK (backup_size IS NULL OR backup_size >= 0),
    checksum TEXT,
    backup_status TEXT NOT NULL CHECK (backup_status IN ('pending', 'running', 'completed', 'failed', 'verified')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    completed_at TEXT,
    backup_scope TEXT,
    source_database_engine TEXT,
    database_schema_version INTEGER,
    app_version TEXT,
    manifest_reference TEXT,
    encryption_status TEXT,
    verified_at TEXT,
    retention_until TEXT,
    error_message TEXT
);

CREATE INDEX IF NOT EXISTS idx_backup_records_status_created
    ON backup_records (backup_status, created_at DESC);

CREATE TABLE IF NOT EXISTS restore_records (
    id TEXT PRIMARY KEY NOT NULL,
    backup_record_id TEXT NOT NULL REFERENCES backup_records(id),
    pre_restore_backup_id TEXT REFERENCES backup_records(id),
    restore_target TEXT NOT NULL,
    restore_status TEXT NOT NULL CHECK (restore_status IN ('pending', 'running', 'completed', 'failed', 'verified')),
    started_at TEXT,
    completed_at TEXT,
    error_message TEXT,
    verification_status TEXT,
    restored_schema_version INTEGER,
    operator_id TEXT
);

CREATE INDEX IF NOT EXISTS idx_restore_records_backup
    ON restore_records (backup_record_id);
