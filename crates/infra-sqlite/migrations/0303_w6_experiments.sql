-- W6-04：创作实验——实验主表、实验组/对照组、参与项目、观察指标、实验结果。
-- （docs/04 §5.10；docs/02 §11.5 EXP-001；docs/13 §6.2；docs/17 §5.4）。
-- 号段：W6 0300–0399；0300=W6-01、0301=W6-02、0302=W6-03 已用，本文件为 0303；迁移文件固定不可变。

-- 实验主表（docs/04 §5.10 experiments）。
-- experiment_type 区分严格随机实验 / 准实验 / 观察性比较（EXP-001）。
CREATE TABLE experiments (
    id               TEXT PRIMARY KEY,
    experiment_name  TEXT NOT NULL,
    objective        TEXT,
    hypothesis       TEXT,
    experiment_type  TEXT NOT NULL CHECK (experiment_type IN (
                         'randomized_experiment', 'quasi_experiment', 'observational_comparison'
                     )),
    experiment_status TEXT NOT NULL DEFAULT 'draft' CHECK (experiment_status IN (
                         'draft', 'running', 'completed', 'archived'
                     )),
    start_at         TEXT,
    end_at           TEXT,
    created_at       TEXT NOT NULL
);

-- 实验组与对照组（docs/04 §5.10 experiment_variants）。
-- variable_configuration_json 为该组变量配置的原始 JSON 文本，标准化不覆盖原始配置。
CREATE TABLE experiment_variants (
    id                          TEXT PRIMARY KEY,
    experiment_id               TEXT NOT NULL,
    variant_name                TEXT NOT NULL,
    variant_type                TEXT NOT NULL CHECK (variant_type IN ('treatment', 'control')),
    variable_configuration_json TEXT,
    UNIQUE (experiment_id, variant_name),
    FOREIGN KEY (experiment_id) REFERENCES experiments (id) ON DELETE CASCADE
);

-- 参与实验的内容项目（docs/04 §5.10 experiment_projects；UNIQUE(experiment_id, project_id)）。
CREATE TABLE experiment_projects (
    id            TEXT PRIMARY KEY,
    experiment_id TEXT NOT NULL,
    variant_id    TEXT,
    project_id    TEXT NOT NULL,
    UNIQUE (experiment_id, project_id),
    FOREIGN KEY (experiment_id) REFERENCES experiments (id) ON DELETE CASCADE,
    FOREIGN KEY (variant_id) REFERENCES experiment_variants (id) ON DELETE SET NULL,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT
);

-- 实验评价指标（docs/04 §5.10 experiment_metrics）。
CREATE TABLE experiment_metrics (
    id               TEXT PRIMARY KEY,
    experiment_id   TEXT NOT NULL,
    metric_code     TEXT NOT NULL,
    evaluation_method TEXT,
    UNIQUE (experiment_id, metric_code),
    FOREIGN KEY (experiment_id) REFERENCES experiments (id) ON DELETE CASCADE
);

-- 实验结果（docs/04 §5.10 experiment_results）。
-- 结论必须记录样本范围与局限；统计结果为原始 JSON 文本，缺失以 NULL 承载，不伪造统计量。
CREATE TABLE experiment_results (
    id                    TEXT PRIMARY KEY,
    experiment_id         TEXT NOT NULL,
    result_summary        TEXT,
    statistical_result_json TEXT,
    limitations           TEXT,
    conclusion            TEXT,
    created_at            TEXT NOT NULL,
    FOREIGN KEY (experiment_id) REFERENCES experiments (id) ON DELETE CASCADE
);

CREATE INDEX idx_experiment_variants_experiment ON experiment_variants (experiment_id);
CREATE INDEX idx_experiment_projects_experiment ON experiment_projects (experiment_id);
CREATE INDEX idx_experiment_metrics_experiment ON experiment_metrics (experiment_id);
CREATE INDEX idx_experiment_results_experiment ON experiment_results (experiment_id);
