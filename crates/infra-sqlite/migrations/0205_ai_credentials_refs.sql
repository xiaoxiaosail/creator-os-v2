-- 0205: AI 凭据引用表（只存安全存储引用，不存明文密钥）。
-- 口径：docs/04 V1.2.5（ai_credentials_refs 字段与禁止字段）、docs/16 凭据安全；
--       号段 W3 0200–0299。
-- 安全约束（M0-N-11）：禁止 api_key / secret_value / 明文 token 等字段；实际凭据由操作系统
-- 安全存储（Windows 凭据管理器 / keyring / secret service）保管，本表只存关联引用。
-- 跨域说明：provider_id 指向后续 W3-10 落地的 ai_providers 表；该表尚未在本卡创建，
-- 此处不建跨表外键，引用一致性由领域服务层校验。

CREATE TABLE IF NOT EXISTS ai_credentials_refs (
    id TEXT PRIMARY KEY NOT NULL,
    provider_id TEXT,
    credential_name TEXT NOT NULL,
    secure_storage_type TEXT NOT NULL,
    secure_storage_ref TEXT NOT NULL,
    credential_status TEXT NOT NULL DEFAULT 'pending',
    last_verified_at TEXT,
    last_error_code TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(credential_name) > 0),
    CHECK (length(secure_storage_type) > 0),
    CHECK (length(secure_storage_ref) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_credentials_refs_provider
    ON ai_credentials_refs (provider_id);
