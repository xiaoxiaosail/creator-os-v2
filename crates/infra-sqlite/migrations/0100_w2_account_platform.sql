-- 0100: 用户与账号模块（平台字典、创作者账号、账号历史指标、账号平台参数）。
-- 口径：docs/04 §5.1（users/platforms/creator_accounts/account_metrics/account_platform_settings）、
--       docs/02 CORE-002 账号管理、docs/17 §5.2 账号/平台命令；
--       V1.2.3（主键/外键 RESTRICT/revision 乐观锁/审计字段）、V1.2.10（唯一约束清单）。
-- 说明：users 表属 RBAC（P1，W0-2027-01-01-03 M0-B-01 冻结不建），本迁移只建下列 4 张表。

-- 平台字典（只读；平台新增/维护属后续系统域卡，本卡只提供字典读取命令）。
CREATE TABLE IF NOT EXISTS platforms (
    id TEXT PRIMARY KEY NOT NULL,
    platform_code TEXT NOT NULL,
    platform_name TEXT NOT NULL,
    platform_type TEXT NOT NULL DEFAULT 'other',
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (platform_code),
    CHECK (length(platform_code) > 0),
    CHECK (length(platform_name) > 0)
);

CREATE INDEX IF NOT EXISTS idx_platforms_status
    ON platforms (status);

-- 实际运营的自媒体账号（单人多账号；users 与账号必须区分）。
CREATE TABLE IF NOT EXISTS creator_accounts (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    platform_id TEXT NOT NULL REFERENCES platforms(id) ON DELETE RESTRICT,
    account_identifier TEXT,
    account_type TEXT,
    homepage_url TEXT,
    positioning TEXT,
    content_direction TEXT,
    target_audience TEXT,
    content_style TEXT,
    operation_goal TEXT,
    business_goal TEXT,
    update_frequency TEXT,
    description TEXT,
    note TEXT,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    deleted_at TEXT,
    UNIQUE (platform_id, account_identifier),
    CHECK (length(name) > 0)
);

CREATE INDEX IF NOT EXISTS idx_creator_accounts_platform
    ON creator_accounts (platform_id);

CREATE INDEX IF NOT EXISTS idx_creator_accounts_status
    ON creator_accounts (status);

-- 账号历史指标（事实表，只追加；采集/写入归后续采集卡，本卡只建基础结构）。
CREATE TABLE IF NOT EXISTS account_metrics (
    id TEXT PRIMARY KEY NOT NULL,
    creator_account_id TEXT NOT NULL REFERENCES creator_accounts(id) ON DELETE RESTRICT,
    metric_date TEXT NOT NULL,
    follower_count INTEGER CHECK (follower_count IS NULL OR follower_count >= 0),
    total_views INTEGER CHECK (total_views IS NULL OR total_views >= 0),
    total_interactions INTEGER CHECK (total_interactions IS NULL OR total_interactions >= 0),
    collected_at TEXT NOT NULL,
    source_type TEXT,
    UNIQUE (creator_account_id, metric_date, collected_at)
);

CREATE INDEX IF NOT EXISTS idx_account_metrics_account
    ON account_metrics (creator_account_id, metric_date);

-- 账号的平台参数（按 setting_code 存 JSON；schema_version 随参数结构演进）。
CREATE TABLE IF NOT EXISTS account_platform_settings (
    id TEXT PRIMARY KEY NOT NULL,
    creator_account_id TEXT NOT NULL REFERENCES creator_accounts(id) ON DELETE RESTRICT,
    setting_code TEXT NOT NULL,
    setting_value_json TEXT NOT NULL,
    schema_version INTEGER NOT NULL DEFAULT 1 CHECK (schema_version >= 1),
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (creator_account_id, setting_code),
    CHECK (length(setting_code) > 0)
);

-- 0002 建审计表时遗漏 docs/16 §9.1 要求的 trace_id 关联列；0100 以纯加列方式补齐
-- （不改写 0002 已合并迁移）。trace_id 与 correlation_id / request_id 同属调用链路关联字段。
ALTER TABLE audit_logs ADD COLUMN trace_id TEXT;
