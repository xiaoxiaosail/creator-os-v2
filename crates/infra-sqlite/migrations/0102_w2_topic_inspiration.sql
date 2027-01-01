-- W2-03：灵感、选题、选题来源 / 项目关联 / 评分关联与灵感↔选题关联（docs/04 §5.3、
-- V1.2.1；docs/02 CREA-001/002；docs/03 §5.2）。
-- 号段：W2 0100–0199；本文件固定不可变（docs/22 附录 D、docs/04 §3.5）。

-- 灵感记录（docs/02 CREA-001；快速创建、记录来源、可转正式选题）。
CREATE TABLE inspirations (
    id            TEXT PRIMARY KEY,
    title         TEXT NOT NULL,
    content       TEXT,
    source_type   TEXT,
    source_url    TEXT,
    captured_at   TEXT,
    revision      INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at    TEXT NOT NULL,
    archived_at   TEXT,
    deleted_at    TEXT
);

-- 选题（docs/04 §5.3 topics；选题状态见 docs/03 §5.2）。
CREATE TABLE topics (
    id             TEXT PRIMARY KEY,
    title          TEXT NOT NULL,
    core_angle     TEXT,
    target_audience TEXT,
    audience_need  TEXT,
    content_value  TEXT,
    differentiation TEXT,
    content_type   TEXT,
    marketing_goal TEXT,
    priority       TEXT,
    topic_status   TEXT NOT NULL DEFAULT 'pending_filtering'
                   CHECK (topic_status IN (
                       'inspiration_collecting', 'pending_filtering', 'pending_research',
                       'researching', 'pending_project', 'approved', 'deferred', 'abandoned'
                   )),
    revision       INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at     TEXT NOT NULL,
    updated_at     TEXT NOT NULL,
    archived_at    TEXT,
    deleted_at     TEXT
);

-- 选题来源（docs/04 §5.3 topic_sources）。
CREATE TABLE topic_sources (
    id              TEXT PRIMARY KEY,
    topic_id        TEXT NOT NULL,
    source_type     TEXT,
    source_reference TEXT,
    description     TEXT,
    FOREIGN KEY (topic_id) REFERENCES topics (id) ON DELETE CASCADE
);

-- 选题 ↔ 项目关联（docs/04 §5.3 topic_projects；docs/04 V1.2.1 多对多）。
CREATE TABLE topic_projects (
    id            TEXT PRIMARY KEY,
    topic_id      TEXT NOT NULL,
    project_id    TEXT NOT NULL,
    relation_type TEXT NOT NULL,
    UNIQUE (topic_id, project_id, relation_type),
    FOREIGN KEY (topic_id)   REFERENCES topics (id)          ON DELETE CASCADE,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE CASCADE
);

-- 选题评分关联（评分明细以 scoring_runs / scoring_items 为准）。
CREATE TABLE topic_evaluations (
    id               TEXT PRIMARY KEY,
    topic_id         TEXT NOT NULL,
    scoring_run_id   TEXT,
    evaluation_status TEXT,
    created_at       TEXT NOT NULL,
    FOREIGN KEY (topic_id) REFERENCES topics (id) ON DELETE CASCADE
);

-- 灵感 ↔ 选题关联（docs/04 V1.2.1；转换保留原灵感与关联）。
CREATE TABLE inspiration_topic_links (
    id             TEXT PRIMARY KEY,
    inspiration_id TEXT NOT NULL,
    topic_id       TEXT NOT NULL,
    relation_type  TEXT NOT NULL,
    created_at     TEXT NOT NULL,
    UNIQUE (inspiration_id, topic_id, relation_type),
    FOREIGN KEY (inspiration_id) REFERENCES inspirations (id) ON DELETE CASCADE,
    FOREIGN KEY (topic_id)       REFERENCES topics (id)       ON DELETE CASCADE
);

CREATE INDEX idx_topics_status ON topics (topic_status);
CREATE INDEX idx_topics_priority ON topics (priority);
CREATE INDEX idx_topics_updated ON topics (updated_at);
CREATE INDEX idx_inspirations_source ON inspirations (source_type);
CREATE INDEX idx_topic_sources_topic ON topic_sources (topic_id);
CREATE INDEX idx_topic_projects_topic ON topic_projects (topic_id);
CREATE INDEX idx_topic_projects_project ON topic_projects (project_id);
CREATE INDEX idx_topic_evaluations_topic ON topic_evaluations (topic_id);
CREATE INDEX idx_inspiration_links_topic ON inspiration_topic_links (topic_id);
CREATE INDEX idx_inspiration_links_inspiration ON inspiration_topic_links (inspiration_id);
