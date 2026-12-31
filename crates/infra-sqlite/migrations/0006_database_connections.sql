-- 0006: 数据库连接配置元数据表。
-- 口径：docs/04 V1.2.8（database_connections 字段：id、connection_name、database_type、
--       configuration_json、active_status、created_at）；04 §3.3 / 06 §12.3。
-- 安全约束（M0-N-11）：数据库密码、API Key、Token 等敏感凭据不得写入本表或
-- configuration_json，只能走系统安全凭据存储并以引用方式关联；本表只存连接类型、
-- 主机/路径等非敏感配置与凭据引用标识。

CREATE TABLE IF NOT EXISTS database_connections (
    id TEXT PRIMARY KEY NOT NULL,
    connection_name TEXT NOT NULL UNIQUE,
    database_type TEXT NOT NULL,
    configuration_json TEXT NOT NULL,
    active_status TEXT NOT NULL DEFAULT 'active'
        CHECK (active_status IN ('active', 'inactive')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(connection_name) > 0),
    CHECK (length(database_type) > 0),
    CHECK (length(configuration_json) > 0)
);

CREATE INDEX IF NOT EXISTS idx_database_connections_active
    ON database_connections (active_status);
