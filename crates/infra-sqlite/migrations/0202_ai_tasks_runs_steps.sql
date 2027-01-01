-- 0202: AI 任务主表、任务执行记录与任务步骤表。
-- 口径：docs/04 V1.2.5（ai_tasks / ai_task_runs / ai_task_steps 字段、约束与状态枚举）、
--       docs/07 §9.2 状态流转、docs/10 §8.1 AI 任务步骤；号段 W3 0200–0299。
-- 跨域引用：provider_id/model_id 指向后续 Provider/模型目录表（W3-10），related_project_id
-- 指向内容域 content_projects；本卡不建跨表外键，由领域服务层校验（docs/04 V1.2.13）。

CREATE TABLE IF NOT EXISTS ai_tasks (
    id TEXT PRIMARY KEY NOT NULL,
    task_name TEXT NOT NULL,
    task_type TEXT NOT NULL,
    connection_type TEXT NOT NULL CHECK (connection_type IN ('external_mcp', 'direct_api', 'manual')),
    provider_id TEXT,
    model_id TEXT,
    client_id TEXT REFERENCES ai_clients(id),
    source_module TEXT NOT NULL,
    source_object_type TEXT,
    source_object_id TEXT,
    related_project_id TEXT,
    task_status TEXT NOT NULL CHECK (task_status IN (
        'pending_submit', 'submitted', 'running', 'waiting_input',
        'pending_review', 'accepted', 'rejected', 'failed', 'cancelled'
    )),
    priority INTEGER NOT NULL DEFAULT 0,
    input_summary TEXT,
    input_reference TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    started_at TEXT,
    completed_at TEXT,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(task_name) > 0),
    CHECK (length(task_type) > 0),
    CHECK (length(source_module) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_tasks_status_priority_created
    ON ai_tasks (task_status, priority, created_at);

CREATE INDEX IF NOT EXISTS idx_ai_tasks_related_project
    ON ai_tasks (related_project_id, created_at DESC);

CREATE TABLE IF NOT EXISTS ai_task_runs (
    id TEXT PRIMARY KEY NOT NULL,
    ai_task_id TEXT NOT NULL REFERENCES ai_tasks(id),
    run_number INTEGER NOT NULL CHECK (run_number >= 1),
    connection_snapshot_json TEXT,
    input_snapshot_json TEXT,
    output_snapshot_json TEXT,
    execution_status TEXT NOT NULL CHECK (execution_status IN (
        'pending', 'running', 'waiting_input', 'succeeded', 'failed', 'cancelled'
    )),
    idempotency_key TEXT,
    started_at TEXT,
    completed_at TEXT,
    error_code TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (ai_task_id, run_number)
);

CREATE INDEX IF NOT EXISTS idx_ai_task_runs_task_run
    ON ai_task_runs (ai_task_id, run_number DESC);

CREATE TABLE IF NOT EXISTS ai_task_steps (
    id TEXT PRIMARY KEY NOT NULL,
    ai_task_run_id TEXT NOT NULL REFERENCES ai_task_runs(id),
    step_number INTEGER NOT NULL CHECK (step_number >= 1),
    step_name TEXT NOT NULL,
    step_type TEXT NOT NULL,
    input_reference TEXT,
    output_reference TEXT,
    step_status TEXT NOT NULL CHECK (step_status IN (
        'pending', 'running', 'succeeded', 'failed', 'skipped', 'cancelled'
    )),
    retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
    error_code TEXT,
    error_message TEXT,
    started_at TEXT,
    completed_at TEXT,
    UNIQUE (ai_task_run_id, step_number),
    CHECK (length(step_name) > 0),
    CHECK (length(step_type) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_task_steps_run
    ON ai_task_steps (ai_task_run_id);
