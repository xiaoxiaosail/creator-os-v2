-- W2-10 制作记录与版本（production_records / production_versions）。
-- 口径：docs/04 §5.6、docs/02 CREA-005；金额按最小货币单位整数存储（docs/04 §3.4、V1.2.2），
-- 版本不可覆盖，恢复只生成新版本（docs/05 §7.6）。
-- 说明：0100–0107 号段已由 W2-01…W2-09 占用，本卡顺延使用 0108。

CREATE TABLE production_records (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    production_type TEXT NOT NULL CHECK (production_type IN ('shooting', 'editing')),
    production_status TEXT NOT NULL DEFAULT 'planned'
        CHECK (production_status IN ('planned', 'in_progress', 'completed', 'needs_retake')),
    shooting_date TEXT,
    location TEXT,
    needs_retake INTEGER NOT NULL DEFAULT 0 CHECK (needs_retake IN (0, 1)),
    duration_ms INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    cost_minor INTEGER CHECK (cost_minor IS NULL OR cost_minor >= 0),
    currency_code TEXT,
    notes TEXT,
    started_at TEXT,
    completed_at TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT
);

CREATE TABLE production_versions (
    id TEXT PRIMARY KEY,
    production_record_id TEXT NOT NULL,
    asset_id TEXT NOT NULL,
    version_number INTEGER NOT NULL CHECK (version_number >= 1),
    version_type TEXT NOT NULL CHECK (version_type IN ('edit', 'final')),
    change_summary TEXT,
    restored_from_version_id TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL,
    UNIQUE (production_record_id, version_number),
    FOREIGN KEY (production_record_id) REFERENCES production_records (id) ON DELETE RESTRICT,
    FOREIGN KEY (asset_id) REFERENCES assets (id) ON DELETE RESTRICT,
    FOREIGN KEY (restored_from_version_id) REFERENCES production_versions (id) ON DELETE RESTRICT
);

CREATE INDEX idx_production_records_project
    ON production_records (project_id);
CREATE INDEX idx_production_versions_record
    ON production_versions (production_record_id, version_number);
