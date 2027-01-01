-- W2-04：存储根与素材模型（逻辑资产 + 物理位置）
-- 口径：docs/04 §5.4、V1.2.4 F、V1.2.9–V1.2.11；docs/02 ASSET-001–003；docs/06 第 7 章、§12.4；
--       W0 裁决 W0-2027-01-01-W2-04。
-- 号段：W2 0100–0199；0103 已由 W2-07 占用，本卡取 0104。已合并迁移不可修改。

-- 存储根（root_path 允许本机绝对路径或 NAS/SMB UNC 路径；相对路径基准）。
CREATE TABLE storage_roots (
    id                TEXT PRIMARY KEY,
    storage_name      TEXT NOT NULL,
    storage_type      TEXT NOT NULL CHECK (storage_type IN ('local', 'nas')),
    root_path         TEXT NOT NULL,
    priority          INTEGER NOT NULL DEFAULT 0,
    status            TEXT NOT NULL DEFAULT 'offline' CHECK (status IN ('online', 'offline')),
    last_checked_at   TEXT,
    last_error        TEXT,
    capabilities_json TEXT,
    is_default        INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    CHECK (length(storage_name) > 0),
    CHECK (length(root_path) > 0)
);

-- 逻辑素材身份（不保存物理路径；storage_status 五种规范值）。
CREATE TABLE assets (
    id                 TEXT PRIMARY KEY,
    file_name          TEXT NOT NULL,
    original_file_name TEXT NOT NULL,
    file_extension     TEXT,
    mime_type          TEXT,
    file_size          INTEGER NOT NULL DEFAULT 0 CHECK (file_size >= 0),
    sha256             TEXT,
    media_type         TEXT NOT NULL DEFAULT 'other'
        CHECK (media_type IN ('image', 'video', 'audio', 'pdf', 'word', 'excel', 'text', 'webpage', 'other')),
    duration_ms        INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    width              INTEGER,
    height             INTEGER,
    storage_status     TEXT NOT NULL DEFAULT 'offline'
        CHECK (storage_status IN ('online', 'offline', 'pending_sync', 'path_invalid', 'migrating')),
    archived_at        TEXT,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL,
    CHECK (length(file_name) > 0)
);

-- 素材物理副本位置（相对 root_path 定位；唯一约束见 V1.2.4 F / V1.2.10）。
CREATE TABLE asset_locations (
    id                 TEXT PRIMARY KEY,
    asset_id           TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
    storage_root_id    TEXT NOT NULL REFERENCES storage_roots(id) ON DELETE RESTRICT,
    relative_path      TEXT NOT NULL,
    availability_status TEXT NOT NULL DEFAULT 'unavailable'
        CHECK (availability_status IN ('available', 'unavailable')),
    last_checked_at    TEXT,
    created_at         TEXT NOT NULL,
    UNIQUE (asset_id, storage_root_id, relative_path),
    CHECK (length(relative_path) > 0)
);

-- 多算法哈希（P0 仅 sha256；按 digest 去重）。
CREATE TABLE asset_hashes (
    id          TEXT PRIMARY KEY,
    asset_id    TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
    algorithm   TEXT NOT NULL DEFAULT 'sha256' CHECK (algorithm IN ('sha256')),
    digest      TEXT NOT NULL,
    verified_at TEXT,
    created_at  TEXT NOT NULL,
    UNIQUE (algorithm, digest, asset_id),
    CHECK (length(digest) > 0)
);

-- 全局标签字典 tags 已由 0101_w2_content_project.sql 按 V1.2.9 创建，本卡直接复用，不重复建表。

-- 素材标签关联。
CREATE TABLE asset_tags (
    id         TEXT PRIMARY KEY,
    asset_id   TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
    tag_id     TEXT NOT NULL REFERENCES tags(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL,
    UNIQUE (asset_id, tag_id)
);

-- 可扩展素材属性（版本化 JSON）。
CREATE TABLE asset_metadata (
    id                       TEXT PRIMARY KEY,
    asset_id                 TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
    metadata_schema_version  TEXT NOT NULL DEFAULT '1',
    metadata_json            TEXT NOT NULL,
    updated_at               TEXT NOT NULL,
    UNIQUE (asset_id, metadata_schema_version),
    CHECK (json_valid(metadata_json))
);

-- 项目与素材关联（usage_type 开放短文本，默认 reference）。
CREATE TABLE project_assets (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL REFERENCES content_projects(id) ON DELETE RESTRICT,
    asset_id    TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
    usage_type  TEXT NOT NULL DEFAULT 'reference',
    description TEXT,
    created_at  TEXT NOT NULL,
    UNIQUE (project_id, asset_id, usage_type)
);

CREATE INDEX idx_asset_locations_root_availability
    ON asset_locations (storage_root_id, availability_status);
CREATE INDEX idx_asset_locations_asset ON asset_locations (asset_id);
CREATE INDEX idx_assets_sha256 ON assets (sha256);
CREATE INDEX idx_assets_storage_status ON assets (storage_status);
CREATE INDEX idx_asset_hashes_digest ON asset_hashes (algorithm, digest);
CREATE INDEX idx_asset_tags_tag ON asset_tags (tag_id);
CREATE INDEX idx_project_assets_asset ON project_assets (asset_id);
