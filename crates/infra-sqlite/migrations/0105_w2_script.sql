-- W2-08 文案聚合与不可变版本（docs/04 §5.6 scripts / script_versions；docs/02 CREA-003；
-- W0 冻结 F2/F4/F6：规范化文档 JSON 入库、后端派生纯文本、入库前校验清洗）。

CREATE TABLE scripts (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL,
    current_version_id TEXT,
    script_status TEXT NOT NULL DEFAULT 'draft'
        CHECK (script_status IN ('draft', 'approved')),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT
);

CREATE TABLE script_versions (
    id TEXT PRIMARY KEY,
    script_id TEXT NOT NULL,
    version_number INTEGER NOT NULL CHECK (version_number >= 1),
    title TEXT NOT NULL,
    -- 五个富文本段存规范化文档 JSON 字符串；HTML 不作入库格式（F2）。
    opening TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '',
    ending TEXT NOT NULL DEFAULT '',
    call_to_action TEXT NOT NULL DEFAULT '',
    publish_caption TEXT NOT NULL DEFAULT '',
    -- 后端从文档 JSON 派生的纯文本，用于字数统计与纯文本 diff（F4）。
    plain_text TEXT NOT NULL DEFAULT '',
    hashtags_json TEXT NOT NULL DEFAULT '[]',
    version_source TEXT NOT NULL
        CHECK (version_source IN ('manual', 'ai', 'restore')),
    change_summary TEXT,
    restored_from_version_id TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL,
    UNIQUE (script_id, version_number),
    FOREIGN KEY (script_id) REFERENCES scripts (id) ON DELETE CASCADE
);

CREATE INDEX idx_scripts_project ON scripts (project_id);
CREATE INDEX idx_script_versions_script ON script_versions (script_id, version_number DESC);
