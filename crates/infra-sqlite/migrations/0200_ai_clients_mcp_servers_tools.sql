-- 0200: 外部 AI 客户端、MCP 服务与 MCP 工具表。
-- 口径：docs/04 V1.2.5（ai_clients / mcp_servers / mcp_tools 字段与约束）、
--       docs/07 §9.1 表映射；号段 W3 0200–0299（docs/22 附录 D）。
-- 安全约束：客户端内部模型、Token、成本不可验证时保持 NULL/unknown，不写入伪造记录。

CREATE TABLE IF NOT EXISTS ai_clients (
    id TEXT PRIMARY KEY NOT NULL,
    client_code TEXT NOT NULL UNIQUE,
    client_name TEXT NOT NULL,
    client_type TEXT NOT NULL CHECK (client_type IN ('doubao', 'workbuddy', 'other')),
    connection_type TEXT NOT NULL CHECK (connection_type IN ('mcp_stdio', 'mcp_http', 'manual', 'other')),
    endpoint TEXT,
    connection_status TEXT NOT NULL DEFAULT 'unknown',
    capabilities_json TEXT,
    last_connected_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(client_code) > 0),
    CHECK (length(client_name) > 0)
);

CREATE TABLE IF NOT EXISTS mcp_servers (
    id TEXT PRIMARY KEY NOT NULL,
    server_code TEXT NOT NULL UNIQUE,
    server_name TEXT NOT NULL,
    transport_type TEXT,
    endpoint TEXT,
    command TEXT,
    arguments_json TEXT,
    environment_ref TEXT,
    configuration_json TEXT NOT NULL,
    server_status TEXT NOT NULL DEFAULT 'unknown',
    last_health_check_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(server_code) > 0),
    CHECK (length(server_name) > 0)
);

CREATE TABLE IF NOT EXISTS mcp_tools (
    id TEXT PRIMARY KEY NOT NULL,
    server_id TEXT NOT NULL REFERENCES mcp_servers(id),
    tool_name TEXT NOT NULL,
    tool_description TEXT,
    input_schema_json TEXT NOT NULL,
    output_schema_json TEXT,
    tool_status TEXT NOT NULL DEFAULT 'unknown',
    version TEXT NOT NULL,
    discovered_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (server_id, tool_name, version),
    CHECK (length(tool_name) > 0),
    CHECK (length(version) > 0)
);

CREATE INDEX IF NOT EXISTS idx_mcp_tools_server
    ON mcp_tools (server_id);
