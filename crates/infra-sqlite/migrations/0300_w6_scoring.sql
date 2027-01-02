-- W6-01：评分域——评分模型、模型版本、维度、模型维度配置、评分运行、评分明细、证据关联、模型实验
-- （docs/04 §5.7、V1.2.5；docs/02 SCORE-001–004；docs/13 §2–§6；docs/17 §5.4）。
-- 号段：W6 0300–0399；本文件固定不可变（docs/22 附录 D、docs/04 §3.5）。

-- 评分模型（docs/04 §5.7 scoring_models；类别见 docs/13 §2.3）。
CREATE TABLE scoring_models (
    id              TEXT PRIMARY KEY,
    model_code      TEXT NOT NULL UNIQUE,
    model_name      TEXT NOT NULL,
    model_category  TEXT NOT NULL CHECK (model_category IN (
                        'topic', 'script', 'storyboard', 'video', 'marketing', 'composite'
                    )),
    description     TEXT,
    applicable_scope TEXT,
    status          TEXT NOT NULL DEFAULT 'draft' CHECK (status IN (
                        'draft', 'enabled', 'disabled', 'archived'
                    )),
    created_at      TEXT NOT NULL
);

-- 评分模型版本（docs/04 §5.7 scoring_model_versions；版本状态见 docs/13 §6.1）。
-- 正式版本不可变：维度、权重、评分标准修改必须创建新版本，旧版本及其评分结果保留。
CREATE TABLE scoring_model_versions (
    id                  TEXT PRIMARY KEY,
    scoring_model_id    TEXT NOT NULL,
    version_number      INTEGER NOT NULL CHECK (version_number >= 1),
    version_status      TEXT NOT NULL DEFAULT 'draft' CHECK (version_status IN (
                            'draft', 'enabled', 'disabled', 'archived'
                        )),
    effective_from      TEXT,
    created_by          TEXT,
    created_at          TEXT NOT NULL,
    UNIQUE (scoring_model_id, version_number),
    FOREIGN KEY (scoring_model_id) REFERENCES scoring_models (id) ON DELETE RESTRICT
);

-- 评分维度（docs/04 §5.7 scoring_dimensions；支持一级/二级维度，仅叶子维度参与打分）。
CREATE TABLE scoring_dimensions (
    id                  TEXT PRIMARY KEY,
    dimension_code      TEXT NOT NULL UNIQUE,
    dimension_name      TEXT NOT NULL,
    description         TEXT,
    parent_dimension_id TEXT,
    FOREIGN KEY (parent_dimension_id) REFERENCES scoring_dimensions (id) ON DELETE RESTRICT
);

-- 模型 ↔ 维度配置（docs/04 §5.7 scoring_model_dimensions；评分方法见 docs/13 §4.1）。
CREATE TABLE scoring_model_dimensions (
    id                      TEXT PRIMARY KEY,
    model_version_id        TEXT NOT NULL,
    dimension_id             TEXT NOT NULL,
    weight                   REAL NOT NULL CHECK (weight >= 0 AND weight <= 1),
    scoring_method           TEXT NOT NULL CHECK (scoring_method IN (
                                'rubric_manual', 'ai_assisted', 'hybrid', 'deterministic'
                            )),
    evaluation_rules_json    TEXT,
    sort_order               INTEGER NOT NULL DEFAULT 0,
    UNIQUE (model_version_id, dimension_id),
    FOREIGN KEY (model_version_id) REFERENCES scoring_model_versions (id) ON DELETE CASCADE,
    FOREIGN KEY (dimension_id) REFERENCES scoring_dimensions (id) ON DELETE RESTRICT
);

-- 评分运行（docs/04 §5.7 scoring_runs；绑定对象版本与模型版本，docs/13 §5.5）。
-- total_score 可空：必需维度缺失时总分 NULL（docs/13 §5.3），不按剩余维度放大权重。
CREATE TABLE scoring_runs (
    id                  TEXT PRIMARY KEY,
    project_id          TEXT NOT NULL,
    target_type         TEXT NOT NULL CHECK (target_type IN (
                            'topic', 'script', 'storyboard', 'video', 'marketing'
                        )),
    target_id           TEXT NOT NULL,
    target_version_id  TEXT,
    model_version_id    TEXT NOT NULL,
    total_score         REAL,
    evaluation_status   TEXT NOT NULL CHECK (evaluation_status IN (
                            'pending', 'running', 'completed', 'partial', 'failed', 'cancelled'
                        )),
    evidence_coverage  REAL CHECK (evidence_coverage IS NULL OR (evidence_coverage >= 0 AND evidence_coverage <= 1)),
    scoring_method      TEXT NOT NULL CHECK (scoring_method IN (
                            'rubric_manual', 'ai_assisted', 'hybrid', 'deterministic'
                        )),
    scored_by           TEXT,
    -- 人工调整来源运行：人工复评生成新 run，原 AI 评分保留不覆盖（docs/13 §5.4）。
    source_run_id       TEXT,
    created_at          TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT,
    FOREIGN KEY (model_version_id) REFERENCES scoring_model_versions (id) ON DELETE RESTRICT,
    FOREIGN KEY (source_run_id) REFERENCES scoring_runs (id) ON DELETE SET NULL
);

-- 评分明细（docs/04 §5.7 scoring_items；加权分与总分由服务端计算，docs/13 §5.2）。
CREATE TABLE scoring_items (
    id                      TEXT PRIMARY KEY,
    scoring_run_id          TEXT NOT NULL,
    dimension_id            TEXT NOT NULL,
    score                   REAL NOT NULL CHECK (score >= 0 AND score <= 100),
    weight                  REAL NOT NULL CHECK (weight >= 0 AND weight <= 1),
    weighted_score          REAL,
    explanation             TEXT,
    confidence_level        TEXT CHECK (confidence_level IS NULL OR confidence_level IN (
                                'high', 'medium', 'low'
                            )),
    improvement_suggestion  TEXT,
    UNIQUE (scoring_run_id, dimension_id),
    FOREIGN KEY (scoring_run_id) REFERENCES scoring_runs (id) ON DELETE CASCADE,
    FOREIGN KEY (dimension_id) REFERENCES scoring_dimensions (id) ON DELETE RESTRICT
);

-- 评分 ↔ 研究证据关联（docs/04 §5.7 scoring_evidence_links；证据只能引用系统内真实记录，docs/13 §4.4）。
CREATE TABLE scoring_evidence_links (
    id              TEXT PRIMARY KEY,
    scoring_item_id TEXT NOT NULL,
    evidence_id     TEXT NOT NULL,
    relevance_note  TEXT,
    UNIQUE (scoring_item_id, evidence_id),
    FOREIGN KEY (scoring_item_id) REFERENCES scoring_items (id) ON DELETE CASCADE,
    FOREIGN KEY (evidence_id) REFERENCES research_evidence (id) ON DELETE RESTRICT
);

-- 评分模型实验（docs/04 §5.7 scoring_model_experiments；docs/13 §6.2）。
CREATE TABLE scoring_model_experiments (
    id              TEXT PRIMARY KEY,
    model_version_id TEXT NOT NULL,
    experiment_name TEXT NOT NULL,
    hypothesis      TEXT,
    test_method     TEXT,
    experiment_result TEXT,
    created_at      TEXT NOT NULL,
    FOREIGN KEY (model_version_id) REFERENCES scoring_model_versions (id) ON DELETE CASCADE
);

CREATE INDEX idx_scoring_models_category ON scoring_models (model_category);
CREATE INDEX idx_scoring_model_versions_model ON scoring_model_versions (scoring_model_id);
CREATE INDEX idx_scoring_model_dimensions_version ON scoring_model_dimensions (model_version_id);
CREATE INDEX idx_scoring_runs_project ON scoring_runs (project_id);
CREATE INDEX idx_scoring_runs_target ON scoring_runs (target_type, target_id);
CREATE INDEX idx_scoring_items_run ON scoring_items (scoring_run_id);
CREATE INDEX idx_scoring_evidence_item ON scoring_evidence_links (scoring_item_id);
CREATE INDEX idx_scoring_model_experiments_version ON scoring_model_experiments (model_version_id);
