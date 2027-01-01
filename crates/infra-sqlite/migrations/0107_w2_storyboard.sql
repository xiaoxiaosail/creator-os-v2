-- W2-09 分镜版本与镜头（storyboard_versions / storyboard_shots / shot_assets）。
-- 口径：docs/04 §5.6（V1.2.5）、docs/02 CREA-004；docs/05 §7.6 版本管理、§7.8 分镜编辑。
-- 说明：0106 号段由未合并的 W2-05（素材导入任务链路）占用，本卡顺延使用 0107。

CREATE TABLE storyboard_versions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    script_version_id TEXT NOT NULL,
    version_number INTEGER NOT NULL CHECK (version_number >= 1),
    total_duration_ms INTEGER CHECK (total_duration_ms IS NULL OR total_duration_ms >= 0),
    storyboard_status TEXT NOT NULL DEFAULT 'draft'
        CHECK (storyboard_status IN ('draft', 'approved')),
    restored_from_version_id TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL,
    UNIQUE (project_id, version_number),
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT,
    FOREIGN KEY (script_version_id) REFERENCES script_versions (id) ON DELETE RESTRICT,
    FOREIGN KEY (restored_from_version_id) REFERENCES storyboard_versions (id) ON DELETE RESTRICT
);

CREATE TABLE storyboard_shots (
    id TEXT PRIMARY KEY,
    storyboard_version_id TEXT NOT NULL,
    shot_number INTEGER NOT NULL CHECK (shot_number >= 1),
    duration_ms INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 1),
    shot_size TEXT,
    camera_movement TEXT,
    visual_description TEXT NOT NULL DEFAULT '',
    voiceover TEXT,
    subtitle TEXT,
    audio_notes TEXT,
    location TEXT,
    production_notes TEXT,
    UNIQUE (storyboard_version_id, shot_number),
    FOREIGN KEY (storyboard_version_id) REFERENCES storyboard_versions (id) ON DELETE CASCADE
);

CREATE TABLE shot_assets (
    id TEXT PRIMARY KEY,
    shot_id TEXT NOT NULL,
    asset_id TEXT NOT NULL,
    usage_type TEXT NOT NULL DEFAULT 'reference',
    created_at TEXT NOT NULL,
    UNIQUE (shot_id, asset_id, usage_type),
    FOREIGN KEY (shot_id) REFERENCES storyboard_shots (id) ON DELETE CASCADE,
    FOREIGN KEY (asset_id) REFERENCES assets (id) ON DELETE RESTRICT
);

CREATE INDEX idx_storyboard_versions_project
    ON storyboard_versions (project_id);
CREATE INDEX idx_storyboard_shots_version
    ON storyboard_shots (storyboard_version_id, shot_number);
CREATE INDEX idx_shot_assets_shot
    ON shot_assets (shot_id);
