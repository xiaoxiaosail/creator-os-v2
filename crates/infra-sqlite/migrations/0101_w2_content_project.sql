-- W2-02：内容项目、14 阶段状态机与项目任务 / 备注 / 标签 / 关联（docs/04 §5.2、V1.2.2–V1.2.4、
-- V1.2.9、V1.2.10、V1.2.13；docs/02 PROJ-001/002；docs/18 §3.2）。
-- 号段：W2 0100–0199；本文件固定不可变（docs/22 附录 D、docs/04 §3.5）。

-- 标签字典（V1.2.9：项目标签 / 素材标签共用同一主表；本卡先落地表结构，CRUD 命令归后续卡）。
CREATE TABLE tags (
    id            TEXT PRIMARY KEY,
    tag_code      TEXT NOT NULL UNIQUE,
    tag_name      TEXT NOT NULL,
    tag_category  TEXT,
    description   TEXT,
    status        TEXT NOT NULL DEFAULT 'active'
                  CHECK (status IN ('active', 'archived')),
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
);

-- 内容项目聚合根（V1.2.3：revision 乐观锁；V1.2.10：账号 / 平台外键 RESTRICT）。
CREATE TABLE content_projects (
    id                  TEXT PRIMARY KEY,
    project_code        TEXT NOT NULL UNIQUE,
    project_name        TEXT NOT NULL,
    creator_account_id  TEXT NOT NULL,
    platform_id        TEXT NOT NULL,
    description         TEXT,
    content_type        TEXT,
    primary_goal        TEXT,
    target_audience     TEXT,
    project_status      TEXT NOT NULL DEFAULT 'inspiration'
                        CHECK (project_status IN (
                            'inspiration', 'pending_planning', 'researching', 'scripting',
                            'storyboarding', 'pending_review', 'pending_shoot', 'shooting',
                            'editing', 'pending_publish', 'published', 'reviewing',
                            'archived', 'paused', 'abandoned'
                        )),
    current_stage       TEXT NOT NULL DEFAULT 'overview'
                        CHECK (current_stage IN (
                            'overview', 'topics', 'research', 'assets', 'script', 'storyboard',
                            'scoring', 'prediction', 'production', 'publish', 'data', 'review',
                            'business', 'history'
                        )),
    planned_publish_at  TEXT,
    actual_publish_at   TEXT,
    created_by          TEXT,
    revision            INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    archived_at         TEXT,
    deleted_at          TEXT,
    FOREIGN KEY (creator_account_id) REFERENCES creator_accounts (id) ON DELETE RESTRICT,
    FOREIGN KEY (platform_id)        REFERENCES platforms (id)        ON DELETE RESTRICT
);

-- 项目 ↔ 标签 多对多关联（V1.2.3：纯关联表，删除项目时级联清理）。
CREATE TABLE project_tags (
    id         TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    tag_id     TEXT NOT NULL,
    UNIQUE (project_id, tag_id),
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE CASCADE,
    FOREIGN KEY (tag_id)     REFERENCES tags (id)             ON DELETE RESTRICT
);

-- 项目阶段记录（docs/18 §3.2 14 阶段；阶段进度按项目逐行记录）。
CREATE TABLE project_stages (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL,
    stage_code  TEXT NOT NULL,
    stage_status TEXT NOT NULL DEFAULT 'pending'
                CHECK (stage_status IN ('pending', 'in_progress', 'completed')),
    started_at  TEXT,
    completed_at TEXT,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    UNIQUE (project_id, stage_code),
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE CASCADE
);

-- 项目任务（软删除）。
CREATE TABLE project_tasks (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL,
    task_name   TEXT NOT NULL,
    task_type   TEXT,
    task_status TEXT NOT NULL DEFAULT 'pending'
                CHECK (task_status IN ('pending', 'in_progress', 'completed', 'cancelled')),
    priority    TEXT,
    due_at      TEXT,
    assigned_to TEXT,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    deleted_at  TEXT,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE CASCADE
);

-- 项目间关联（系列视频 / 上下集等；禁止自指）。
CREATE TABLE project_relations (
    id                  TEXT PRIMARY KEY,
    source_project_id   TEXT NOT NULL,
    target_project_id   TEXT NOT NULL,
    relation_type       TEXT NOT NULL,
    CHECK (source_project_id <> target_project_id),
    UNIQUE (source_project_id, target_project_id, relation_type),
    FOREIGN KEY (source_project_id) REFERENCES content_projects (id) ON DELETE CASCADE,
    FOREIGN KEY (target_project_id) REFERENCES content_projects (id) ON DELETE CASCADE
);

-- 项目备注（软删除）。
CREATE TABLE project_notes (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL,
    content     TEXT NOT NULL,
    note_type   TEXT,
    created_by  TEXT,
    created_at  TEXT NOT NULL,
    deleted_at  TEXT,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE CASCADE
);

CREATE INDEX idx_projects_account ON content_projects (creator_account_id);
CREATE INDEX idx_projects_platform ON content_projects (platform_id);
CREATE INDEX idx_projects_status ON content_projects (project_status);
CREATE INDEX idx_projects_stage ON content_projects (current_stage);
CREATE INDEX idx_projects_deleted ON content_projects (deleted_at);
CREATE INDEX idx_project_tags_project ON project_tags (project_id);
CREATE INDEX idx_project_stages_project ON project_stages (project_id);
CREATE INDEX idx_project_tasks_project ON project_tasks (project_id);
CREATE INDEX idx_project_notes_project ON project_notes (project_id);
