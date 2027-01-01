-- 0201: Skills 定义表（版本化，历史版本只读）。
-- 口径：docs/04 V1.2.5（Skills 与工作流版本）、docs/11 §2.1 逻辑字段；
--       号段 W3 0200–0299（docs/22 附录 D）。
-- 约束：同一 skill_code + skill_version 唯一；内容变更必须创建新版本，不覆盖历史 content/content_hash。

CREATE TABLE IF NOT EXISTS skills (
    id TEXT PRIMARY KEY NOT NULL,
    skill_code TEXT NOT NULL,
    skill_name TEXT NOT NULL,
    skill_version TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('draft', 'enabled', 'disabled', 'archived')),
    description TEXT,
    applicable_task_types_json TEXT,
    applicable_scope_json TEXT,
    content TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    input_schema_json TEXT,
    output_schema_json TEXT,
    required_resources_json TEXT,
    allowed_tools_json TEXT,
    changelog TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (skill_code, skill_version),
    CHECK (length(skill_code) > 0),
    CHECK (length(skill_version) > 0),
    CHECK (length(content_hash) > 0)
);

CREATE INDEX IF NOT EXISTS idx_skills_code_status
    ON skills (skill_code, status);
