-- W6-02：预测域——预测模型、模型版本、特征定义、预测运行、预测结果、特征快照、
-- 预测误差、模型校准、平台/账号基准、受众分组。
-- （docs/04 §5.8、V1.2.2；docs/02 §10 PRED-001–004；docs/14 §2–§7；docs/17 §5.4）。
-- 号段：W6 0300–0399；0300 已由 W6-01 占用，本文件为 0301；迁移文件固定不可变。

-- 预测模型（docs/04 §5.8 prediction_models；适用平台可空表示多平台，docs/14 §6.1）。
CREATE TABLE prediction_models (
    id              TEXT PRIMARY KEY,
    model_code      TEXT NOT NULL UNIQUE,
    model_name      TEXT NOT NULL,
    platform_id     TEXT,
    model_type      TEXT NOT NULL,
    description     TEXT,
    status          TEXT NOT NULL DEFAULT 'draft' CHECK (status IN (
                        'draft', 'enabled', 'disabled', 'archived'
                    )),
    created_at      TEXT NOT NULL,
    FOREIGN KEY (platform_id) REFERENCES platforms (id) ON DELETE RESTRICT
);

-- 预测模型版本（docs/04 §5.8 prediction_model_versions；版本状态见 docs/14 §6.1）。
-- 正式版本不可变：算法、特征 schema、参数、训练/验证信息修改必须创建新版本，旧版本及其预测保留。
CREATE TABLE prediction_model_versions (
    id                      TEXT PRIMARY KEY,
    prediction_model_id     TEXT NOT NULL,
    version_number          INTEGER NOT NULL CHECK (version_number >= 1),
    algorithm_type          TEXT NOT NULL CHECK (algorithm_type IN (
                                'baseline_average', 'statistical_regression',
                                'gradient_boosting', 'other'
                            )),
    feature_schema_version  TEXT NOT NULL,
    model_parameters_json    TEXT,
    training_data_period      TEXT,
    validation_method         TEXT,
    version_status          TEXT NOT NULL DEFAULT 'draft' CHECK (version_status IN (
                                'draft', 'enabled', 'disabled', 'archived'
                            )),
    created_at              TEXT NOT NULL,
    UNIQUE (prediction_model_id, version_number),
    FOREIGN KEY (prediction_model_id) REFERENCES prediction_models (id) ON DELETE RESTRICT
);

-- 预测特征定义（docs/04 §5.8 prediction_features；特征组与数据类型见 docs/14 §3.2/§3.3）。
CREATE TABLE prediction_features (
    id                  TEXT PRIMARY KEY,
    feature_code        TEXT NOT NULL UNIQUE,
    feature_name        TEXT NOT NULL,
    feature_group       TEXT NOT NULL CHECK (feature_group IN (
                            'account', 'content', 'audiovisual', 'audience',
                            'environment', 'spread'
                        )),
    data_type           TEXT NOT NULL CHECK (data_type IN (
                            'numeric', 'categorical', 'boolean', 'text'
                        )),
    description         TEXT,
    availability_rule   TEXT
);

-- 预测运行（docs/04 §5.8 prediction_runs；绑定模型版本、目标版本、数据截止时间，docs/14 §2.2/§5）。
-- 预测记录只追加不覆盖；feature_snapshot_id 可先空，再按状态机补齐快照并回填。
CREATE TABLE prediction_runs (
    id                          TEXT PRIMARY KEY,
    project_id                  TEXT NOT NULL,
    prediction_model_version_id TEXT NOT NULL,
    target_type                 TEXT NOT NULL CHECK (target_type IN (
                                    'topic', 'script', 'storyboard', 'video', 'marketing'
                                )),
    target_id                   TEXT NOT NULL,
    target_version_id           TEXT,
    prediction_time             TEXT NOT NULL,
    prediction_horizon          TEXT,
    platform_id                 TEXT,
    prediction_status           TEXT NOT NULL CHECK (prediction_status IN (
                                    'pending', 'feature_preparing', 'running', 'completed',
                                    'insufficient_data', 'failed', 'cancelled'
                                )),
    data_cutoff_at              TEXT NOT NULL,
    feature_snapshot_id         TEXT,
    created_at                  TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT,
    FOREIGN KEY (prediction_model_version_id) REFERENCES prediction_model_versions (id) ON DELETE RESTRICT,
    FOREIGN KEY (platform_id) REFERENCES platforms (id) ON DELETE RESTRICT,
    FOREIGN KEY (feature_snapshot_id) REFERENCES prediction_feature_snapshots (id) ON DELETE SET NULL
);

-- 预测结果（docs/04 §5.8 prediction_results；三情景/区间/概率口径见 docs/14 §4.2）。
-- predicted_value / lower_bound / upper_bound / confidence_level / probability 均可空：
-- 未预测指标不填 0；无校准依据时 confidence_level / probability 为 NULL，不伪造。
CREATE TABLE prediction_results (
    id                  TEXT PRIMARY KEY,
    prediction_run_id  TEXT NOT NULL,
    metric_code         TEXT NOT NULL,
    predicted_value     REAL,
    lower_bound         REAL,
    upper_bound         REAL,
    confidence_level   REAL CHECK (confidence_level IS NULL OR (confidence_level >= 0 AND confidence_level <= 1)),
    scenario_type       TEXT NOT NULL CHECK (scenario_type IN (
                            'base', 'optimistic', 'pessimistic'
                        )),
    probability         REAL CHECK (probability IS NULL OR (probability >= 0 AND probability <= 1)),
    unit                TEXT,
    created_at          TEXT NOT NULL,
    UNIQUE (prediction_run_id, metric_code, scenario_type),
    FOREIGN KEY (prediction_run_id) REFERENCES prediction_runs (id) ON DELETE CASCADE
);

-- 特征快照（docs/04 §5.8 prediction_feature_snapshots；快照保存后不可修改，docs/14 §3.4）。
CREATE TABLE prediction_feature_snapshots (
    id                      TEXT PRIMARY KEY,
    prediction_run_id       TEXT NOT NULL,
    feature_schema_version  TEXT NOT NULL,
    feature_values_json     TEXT,
    source_summary_json    TEXT,
    created_at              TEXT NOT NULL,
    FOREIGN KEY (prediction_run_id) REFERENCES prediction_runs (id) ON DELETE CASCADE
);

-- 预测误差记录（docs/04 §5.8 prediction_errors；V1.2.2：actual_observation_id 关联
-- performance_observations，废止 actual_performance_id）。
-- performance_observations 由 W6-03 建表；本卡先落列、暂不加 FK，关联校验随 W6-03 迁移补齐。
-- relative_error 在 actual 为 0 或缺失时为 NULL；interval_covered 无区间时为 NULL。
CREATE TABLE prediction_errors (
    id                      TEXT PRIMARY KEY,
    prediction_run_id       TEXT NOT NULL,
    actual_observation_id   TEXT,
    metric_code             TEXT NOT NULL,
    absolute_error          REAL,
    relative_error          REAL,
    interval_covered       INTEGER,
    calculated_at           TEXT NOT NULL,
    UNIQUE (prediction_run_id, metric_code),
    FOREIGN KEY (prediction_run_id) REFERENCES prediction_runs (id) ON DELETE RESTRICT
);

-- 模型校准记录（docs/04 §5.8 model_calibrations；docs/14 §6.4）。
-- 校准结果不能反向修改历史预测；校准前 confidence_level / probability 为 NULL。
CREATE TABLE model_calibrations (
    id                          TEXT PRIMARY KEY,
    prediction_model_version_id TEXT NOT NULL,
    calibration_period_start    TEXT,
    calibration_period_end      TEXT,
    calibration_method          TEXT NOT NULL,
    calibration_parameters_json TEXT,
    validation_result_json      TEXT,
    calibration_status          TEXT NOT NULL DEFAULT 'draft',
    created_at                  TEXT NOT NULL,
    FOREIGN KEY (prediction_model_version_id) REFERENCES prediction_model_versions (id) ON DELETE CASCADE
);

-- 平台 / 账号基准（docs/04 §5.8 platform_baselines；不硬编码基线，由数据计算后落库）。
CREATE TABLE platform_baselines (
    id                  TEXT PRIMARY KEY,
    platform_id         TEXT NOT NULL,
    creator_account_id  TEXT,
    content_type        TEXT NOT NULL,
    metric_code         TEXT NOT NULL,
    baseline_value      REAL,
    sample_size         INTEGER,
    observation_period  TEXT,
    calculation_method  TEXT,
    updated_at          TEXT NOT NULL,
    FOREIGN KEY (platform_id) REFERENCES platforms (id) ON DELETE RESTRICT,
    FOREIGN KEY (creator_account_id) REFERENCES creator_accounts (id) ON DELETE RESTRICT
);

-- 受众分组（docs/04 §5.8 audience_segments）。
CREATE TABLE audience_segments (
    id                  TEXT PRIMARY KEY,
    segment_code        TEXT NOT NULL UNIQUE,
    segment_name        TEXT NOT NULL,
    description         TEXT,
    segmentation_method TEXT,
    criteria_json       TEXT,
    created_at          TEXT NOT NULL
);

CREATE INDEX idx_prediction_models_platform ON prediction_models (platform_id);
CREATE INDEX idx_prediction_model_versions_model ON prediction_model_versions (prediction_model_id);
CREATE INDEX idx_prediction_features_group ON prediction_features (feature_group);
CREATE INDEX idx_prediction_runs_project ON prediction_runs (project_id);
CREATE INDEX idx_prediction_runs_target ON prediction_runs (target_type, target_id);
CREATE INDEX idx_prediction_results_run ON prediction_results (prediction_run_id);
CREATE INDEX idx_prediction_feature_snapshots_run ON prediction_feature_snapshots (prediction_run_id);
CREATE INDEX idx_prediction_errors_run ON prediction_errors (prediction_run_id);
CREATE INDEX idx_model_calibrations_version ON model_calibrations (prediction_model_version_id);
CREATE INDEX idx_platform_baselines_platform ON platform_baselines (platform_id, creator_account_id);
