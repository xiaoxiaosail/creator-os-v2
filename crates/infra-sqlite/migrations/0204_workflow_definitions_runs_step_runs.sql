-- 0204: 工作流定义、运行实例与步骤运行记录表。
-- 口径：docs/04 V1.2.5（workflow_definitions / workflow_runs / workflow_step_runs）、
--       docs/10 §2.1 对象模型、§5.1 运行状态、§5.2 步骤状态、§5.3 重试保留每次 attempt；
--       号段 W3 0200–0299。
-- 约束：定义变更生成新版本；运行实例保存定义快照；步骤每次重试追加新 attempt，不覆盖旧记录。

CREATE TABLE IF NOT EXISTS workflow_definitions (
    id TEXT PRIMARY KEY NOT NULL,
    workflow_code TEXT NOT NULL,
    workflow_name TEXT NOT NULL,
    workflow_version TEXT NOT NULL,
    definition_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('draft', 'enabled', 'disabled')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (workflow_code, workflow_version),
    CHECK (length(workflow_code) > 0),
    CHECK (length(workflow_version) > 0)
);

CREATE TABLE IF NOT EXISTS workflow_runs (
    id TEXT PRIMARY KEY NOT NULL,
    workflow_definition_id TEXT NOT NULL REFERENCES workflow_definitions(id),
    related_project_id TEXT,
    execution_status TEXT NOT NULL CHECK (execution_status IN (
        'pending', 'running', 'waiting_input', 'waiting_approval',
        'succeeded', 'failed', 'cancelled'
    )),
    current_step TEXT,
    execution_context_json TEXT,
    started_at TEXT,
    completed_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_workflow_runs_definition
    ON workflow_runs (workflow_definition_id);

CREATE INDEX IF NOT EXISTS idx_workflow_runs_status_created
    ON workflow_runs (execution_status, created_at);

CREATE TABLE IF NOT EXISTS workflow_step_runs (
    id TEXT PRIMARY KEY NOT NULL,
    workflow_run_id TEXT NOT NULL REFERENCES workflow_runs(id),
    step_code TEXT NOT NULL,
    attempt_number INTEGER NOT NULL CHECK (attempt_number >= 1),
    step_status TEXT NOT NULL CHECK (step_status IN (
        'pending', 'running', 'waiting_input', 'waiting_approval',
        'succeeded', 'failed', 'skipped', 'cancelled'
    )),
    input_snapshot_json TEXT,
    output_snapshot_json TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
    started_at TEXT,
    completed_at TEXT,
    UNIQUE (workflow_run_id, step_code, attempt_number),
    CHECK (length(step_code) > 0)
);

CREATE INDEX IF NOT EXISTS idx_workflow_step_runs_run
    ON workflow_step_runs (workflow_run_id);
