-- 0207: AI Provider、模型目录与健康检查记录（W3-10）。
-- 口径：docs/08 §3 Provider 管理、§4 模型目录、§10.1 健康检查；docs/04 V1.2.5
--       ai_providers / ai_provider_models 字段与约束；号段 W3 0200–0299。
-- 安全约束（docs/16 §3.2/§4）：本表不存 API Key / 明文密钥；凭据本体经
--       CredentialStore（操作系统安全存储）保管，ai_credentials_refs 只存引用。
-- 跨域说明：ai_credentials_refs.provider_id 指向本表 ai_providers.id；
--       ai_tasks.provider_id/model_id 的引用一致性由领域服务层校验。

CREATE TABLE IF NOT EXISTS ai_providers (
    id TEXT PRIMARY KEY NOT NULL,
    provider_code TEXT NOT NULL UNIQUE,
    provider_name TEXT NOT NULL,
    provider_type TEXT NOT NULL CHECK (provider_type IN ('hosted_api', 'compatible_api', 'local_endpoint')),
    api_base_url TEXT NOT NULL,
    protocol_type TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'enabled' CHECK (status IN ('enabled', 'disabled')),
    default_credential_ref_id TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(provider_code) > 0),
    CHECK (length(provider_name) > 0),
    CHECK (length(protocol_type) > 0),
    CHECK (length(api_base_url) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_providers_status
    ON ai_providers (status);

CREATE TABLE IF NOT EXISTS ai_provider_models (
    id TEXT PRIMARY KEY NOT NULL,
    provider_id TEXT NOT NULL REFERENCES ai_providers(id),
    model_code TEXT NOT NULL,
    model_name TEXT NOT NULL,
    model_type TEXT NOT NULL DEFAULT 'text' CHECK (model_type IN ('text', 'multimodal', 'embedding', 'other')),
    supported_capabilities_json TEXT,
    context_window INTEGER,
    max_output_tokens INTEGER,
    input_price_per_million REAL,
    output_price_per_million REAL,
    cached_input_price_per_million REAL,
    currency_code TEXT,
    pricing_unit TEXT,
    pricing_updated_at TEXT,
    model_metadata_json TEXT,
    status TEXT NOT NULL DEFAULT 'enabled' CHECK (status IN ('enabled', 'disabled')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (provider_id, model_code),
    CHECK (length(model_code) > 0),
    CHECK (length(model_name) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_provider_models_provider
    ON ai_provider_models (provider_id, status);

CREATE TABLE IF NOT EXISTS ai_provider_health_checks (
    id TEXT PRIMARY KEY NOT NULL,
    provider_id TEXT NOT NULL REFERENCES ai_providers(id),
    credential_ref_id TEXT,
    check_status TEXT NOT NULL CHECK (check_status IN ('success', 'failure')),
    latency_ms INTEGER,
    error_code TEXT,
    safe_detail TEXT,
    checked_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_ai_provider_health_checks_provider
    ON ai_provider_health_checks (provider_id, checked_at DESC);
