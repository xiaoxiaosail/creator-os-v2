-- 0208: AI 模型路由与默认路由（W3-12）。
-- 口径：docs/08 §7.1 路由对象、§7.3 四步解析、§7.4 默认唯一性、§7.6 运行快照；
--       docs/04 V1.2.5 `ai_model_routes` 字段与约束；号段 W3 0200–0299（0207 已用）。
-- 安全约束（docs/16 §3.2/§4）：本表不存 API Key；凭据只引用 ai_providers.default_credential_ref_id。
-- 约束：同一 task_type + purpose（空 purpose 视为空串）最多一条 is_default=1 且 enabled 的
--       有效默认路由（部分唯一索引）；Provider 与 Model 归属同一服务商由领域服务层校验。

CREATE TABLE IF NOT EXISTS ai_model_routes (
    id TEXT PRIMARY KEY NOT NULL,
    route_code TEXT NOT NULL UNIQUE,
    task_type TEXT NOT NULL,
    purpose TEXT NOT NULL DEFAULT '',
    provider_id TEXT NOT NULL REFERENCES ai_providers(id),
    model_id TEXT NOT NULL REFERENCES ai_provider_models(id),
    priority INTEGER NOT NULL DEFAULT 0,
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    route_config_json TEXT,
    status TEXT NOT NULL DEFAULT 'enabled' CHECK (status IN ('enabled', 'disabled')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(route_code) > 0)
);

-- 同一 task_type + purpose 的有效默认路由唯一（docs/08 §7.4）。
CREATE UNIQUE INDEX IF NOT EXISTS uq_ai_model_routes_default
    ON ai_model_routes (task_type, purpose)
    WHERE is_default = 1 AND status = 'enabled';

CREATE INDEX IF NOT EXISTS idx_ai_model_routes_task
    ON ai_model_routes (task_type, purpose, status);

CREATE INDEX IF NOT EXISTS idx_ai_model_routes_provider_model
    ON ai_model_routes (provider_id, model_id);
