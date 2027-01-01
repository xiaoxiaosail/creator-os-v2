-- W2-05：素材导入任务链路（预检 → 复制 → 校验 → 完成 / 失败 / 取消；docs/04 §5.4
-- file_import_jobs；docs/05 §9.1；docs/10 §6.2；docs/17 §5.3 / §7）。
-- 号段：W2 0100–0199；0100–0105 已占用，本卡取 0106。已合并迁移不可修改。

CREATE TABLE file_import_jobs (
    id                       TEXT PRIMARY KEY,
    source_path              TEXT NOT NULL,
    target_storage_id        TEXT NOT NULL REFERENCES storage_roots (id) ON DELETE RESTRICT,
    asset_id                 TEXT REFERENCES assets (id) ON DELETE SET NULL,
    import_status            TEXT NOT NULL DEFAULT 'pending'
        CHECK (import_status IN ('pending', 'copying', 'verifying', 'completed', 'failed', 'cancelled')),
    progress                 INTEGER NOT NULL DEFAULT 0 CHECK (progress BETWEEN 0 AND 100),
    original_file_name       TEXT NOT NULL,
    file_name                TEXT,
    file_extension           TEXT,
    mime_type                TEXT,
    file_size                INTEGER CHECK (file_size IS NULL OR file_size >= 0),
    sha256                   TEXT,
    media_type               TEXT,
    thumbnail_relative_path  TEXT,
    thumbnail_status         TEXT,
    error_message            TEXT,
    error_code               TEXT,
    attempt_count            INTEGER NOT NULL DEFAULT 1 CHECK (attempt_count >= 1),
    created_at               TEXT NOT NULL,
    completed_at             TEXT,
    updated_at               TEXT NOT NULL,
    CHECK (length(source_path) > 0),
    CHECK (length(original_file_name) > 0)
);

CREATE INDEX idx_file_import_jobs_status ON file_import_jobs (import_status);
CREATE INDEX idx_file_import_jobs_target ON file_import_jobs (target_storage_id);
CREATE INDEX idx_file_import_jobs_asset ON file_import_jobs (asset_id);
