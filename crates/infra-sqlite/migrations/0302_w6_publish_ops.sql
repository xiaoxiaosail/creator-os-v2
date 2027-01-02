-- W6-03：发布记录、采集快照、指标字典、表现观测、运营分析报告与版本。
-- （docs/04 §5.9、V1.2.3；docs/02 §11 OPS-001–004；docs/15 §3.2/§8.1；docs/17 §5.4）。
-- 号段：W6 0300–0399；0300 由 W6-01、0301 由 W6-02 占用，本文件为 0302；迁移文件固定不可变。

-- 指标字典（docs/04 §5.9 performance_metrics；docs/15 §4.1：统一 metric_code，单位与口径在此定义）。
CREATE TABLE performance_metrics (
    id              TEXT PRIMARY KEY,
    metric_code     TEXT NOT NULL UNIQUE,
    metric_name     TEXT NOT NULL,
    metric_category TEXT,
    unit            TEXT,
    description     TEXT
);

-- 发布记录（docs/04 §5.9 publish_records；发布事实源，项目可跨平台 / 重复发布多条）。
-- creator_account_id、platform_id 必须与实际发布账号匹配，匹配规则由服务层校验（docs/04 V1.2.3 B）。
CREATE TABLE publish_records (
    id                  TEXT PRIMARY KEY,
    project_id          TEXT NOT NULL,
    platform_id         TEXT NOT NULL,
    creator_account_id  TEXT NOT NULL,
    title               TEXT NOT NULL,
    caption             TEXT,
    cover_asset_id      TEXT,
    published_at        TEXT,
    platform_content_id TEXT,
    content_url         TEXT,
    publish_status      TEXT NOT NULL DEFAULT 'draft' CHECK (publish_status IN (
                            'draft', 'published', 'archived'
                        )),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT,
    FOREIGN KEY (platform_id) REFERENCES platforms (id) ON DELETE RESTRICT,
    FOREIGN KEY (creator_account_id) REFERENCES creator_accounts (id) ON DELETE RESTRICT,
    FOREIGN KEY (cover_asset_id) REFERENCES assets (id) ON DELETE SET NULL
);

-- 平台范围内内容标识条件唯一（platform_content_id 允许 NULL；NULL 不参与唯一约束）。
CREATE UNIQUE INDEX uq_publish_records_platform_content
    ON publish_records (platform_id, creator_account_id, platform_content_id)
    WHERE platform_content_id IS NOT NULL;

-- 发布数据采集批次（docs/04 §5.9 publish_snapshots；每次采集时间保留，新批次不覆盖旧快照）。
CREATE TABLE publish_snapshots (
    id                  TEXT PRIMARY KEY,
    publish_record_id   TEXT NOT NULL,
    collected_at        TEXT NOT NULL,
    observation_window  TEXT,
    collection_source   TEXT,
    source_reference    TEXT,
    collection_status   TEXT NOT NULL DEFAULT 'pending' CHECK (collection_status IN (
                            'pending', 'collected', 'failed'
                        )),
    created_at          TEXT NOT NULL,
    FOREIGN KEY (publish_record_id) REFERENCES publish_records (id) ON DELETE CASCADE
);

-- 表现观测值（docs/04 §5.9 performance_observations；V1.2.3）。
-- metric_value 为规范化数值；metric_value_text 仅用于非数值型观测并保留平台原始值；
-- 原始字段名 / 原始值 / 单位随批次保留，标准化结果不覆盖原始值（docs/15 §3.2）。
-- UNIQUE (publish_snapshot_id, metric_id)：同一批次同一指标只观测一次，重复导入幂等跳过。
CREATE TABLE performance_observations (
    id                  TEXT PRIMARY KEY,
    publish_snapshot_id TEXT NOT NULL,
    metric_id           TEXT NOT NULL,
    metric_value        REAL,
    metric_value_text   TEXT,
    source_type         TEXT NOT NULL,
    confidence_note     TEXT,
    created_at          TEXT NOT NULL,
    UNIQUE (publish_snapshot_id, metric_id),
    FOREIGN KEY (publish_snapshot_id) REFERENCES publish_snapshots (id) ON DELETE CASCADE,
    FOREIGN KEY (metric_id) REFERENCES performance_metrics (id) ON DELETE RESTRICT
);

-- 运营分析报告（docs/04 §5.9 analytics_reports；报告正文为生成 / 汇总结果，不回写为原始观测）。
CREATE TABLE analytics_reports (
    id                  TEXT PRIMARY KEY,
    report_name         TEXT NOT NULL,
    creator_account_id  TEXT,
    platform_id         TEXT,
    period_start        TEXT,
    period_end          TEXT,
    report_type         TEXT,
    report_content      TEXT,
    created_at          TEXT NOT NULL,
    FOREIGN KEY (creator_account_id) REFERENCES creator_accounts (id) ON DELETE SET NULL,
    FOREIGN KEY (platform_id) REFERENCES platforms (id) ON DELETE SET NULL
);

-- 分析报告版本（docs/04 §5.9 analytics_report_versions；只追加新版本，历史版本不被覆盖）。
CREATE TABLE analytics_report_versions (
    id              TEXT PRIMARY KEY,
    report_id       TEXT NOT NULL,
    version_number  INTEGER NOT NULL CHECK (version_number >= 1),
    content         TEXT,
    created_at      TEXT NOT NULL,
    UNIQUE (report_id, version_number),
    FOREIGN KEY (report_id) REFERENCES analytics_reports (id) ON DELETE CASCADE
);

-- 衔接 W6-02：performance_observations 建表后，为 prediction_errors.actual_observation_id
-- 补齐到观测表的外键（docs/04 V1.2.3：预测误差只引用真实存在的观测）。
-- SQLite 无法对已建表追加 FK，按前向迁移做 12 步表重建：保留原列 / 约束 / 索引，迁移既有数据。
ALTER TABLE prediction_errors RENAME TO prediction_errors_old;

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
    FOREIGN KEY (prediction_run_id) REFERENCES prediction_runs (id) ON DELETE RESTRICT,
    FOREIGN KEY (actual_observation_id) REFERENCES performance_observations (id) ON DELETE RESTRICT
);

INSERT INTO prediction_errors
    (id, prediction_run_id, actual_observation_id, metric_code, absolute_error,
     relative_error, interval_covered, calculated_at)
SELECT id, prediction_run_id, actual_observation_id, metric_code, absolute_error,
       relative_error, interval_covered, calculated_at
FROM prediction_errors_old;

DROP TABLE prediction_errors_old;

CREATE INDEX idx_prediction_errors_run ON prediction_errors (prediction_run_id);

CREATE INDEX idx_publish_records_project ON publish_records (project_id);
CREATE INDEX idx_publish_records_platform_account ON publish_records (platform_id, creator_account_id);
CREATE INDEX idx_publish_snapshots_record ON publish_snapshots (publish_record_id);
CREATE INDEX idx_performance_observations_snapshot ON performance_observations (publish_snapshot_id);
CREATE INDEX idx_performance_observations_metric ON performance_observations (metric_id);
CREATE INDEX idx_analytics_reports_name ON analytics_reports (report_name);
CREATE INDEX idx_analytics_report_versions_report ON analytics_report_versions (report_id);
