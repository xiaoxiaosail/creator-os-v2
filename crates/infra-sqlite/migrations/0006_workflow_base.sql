-- 0006: 工作流定义、执行实例与步骤执行记录（基础结构）。
-- 口径：docs/04 §5.13（workflow_definitions / workflow_runs / workflow_step_runs）、
--       V1.2.10（workflow_definitions UNIQUE(workflow_code, workflow_version)）。
-- 完整工作流语义由 W3 卡片在后续迁移中补充，本卡仅落基础表结构。

CREATE TABLE IF NOT EXISTS workflow_definitions (
    id TEXT PRIMARY KEY NOT NULL,
    workflow_code TEXT NOT NULL,
    workflow_name TEXT NOT NULL,
    workflow_version INTEGER NOT NULL CHECK (workflow_version >= 1),
    definition_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled', 'archived')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (workflow_code, workflow_version)
);

CREATE TABLE IF NOT EXISTS workflow_runs (
    id TEXT PRIMARY KEY NOT NULL,
    workflow_definition_id TEXT NOT NULL REFERENCES workflow_definitions(id),
    related_project_id TEXT,
    execution_status TEXT NOT NULL CHECK (execution_status IN ('pending', 'running', 'succeeded', 'failed', 'cancelled')),
    current_step TEXT,
    execution_context_json TEXT,
    started_at TEXT,
    completed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_workflow_runs_definition
    ON workflow_runs (workflow_definition_id);

CREATE TABLE IF NOT EXISTS workflow_step_runs (
    id TEXT PRIMARY KEY NOT NULL,
    workflow_run_id TEXT NOT NULL REFERENCES workflow_runs(id),
    step_code TEXT NOT NULL,
    step_status TEXT NOT NULL CHECK (step_status IN ('pending', 'running', 'succeeded', 'failed', 'cancelled')),
    input_snapshot_json TEXT,
    output_snapshot_json TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
    started_at TEXT,
    completed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_workflow_step_runs_run
    ON workflow_step_runs (workflow_run_id);
