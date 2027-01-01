-- 0203: AI 产出物、产出物审核、工具调用、用量记录与执行前审批表。
-- 口径：docs/04 V1.2.5（ai_task_artifacts / ai_task_approvals / ai_tool_calls /
--       ai_usage_records / ai_approvals 字段与状态枚举）、docs/09 §3.1 审批记录模型、
--       docs/12 §5 产出物审核状态；号段 W3 0200–0299。
-- 安全约束：工具调用与用量记录不得写入 API Key、密码或完整敏感参数；Token 未知为 NULL，
-- 实际成本未出账时 actual_cost_minor 为 NULL，不估算伪装免费。

CREATE TABLE IF NOT EXISTS ai_task_artifacts (
    id TEXT PRIMARY KEY NOT NULL,
    ai_task_run_id TEXT NOT NULL REFERENCES ai_task_runs(id),
    artifact_type TEXT NOT NULL,
    artifact_reference TEXT NOT NULL,
    artifact_version TEXT,
    target_object_type TEXT,
    target_object_id TEXT,
    review_status TEXT NOT NULL CHECK (review_status IN (
        'pending', 'accepted', 'partial_accepted', 'rejected'
    )),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(artifact_type) > 0),
    CHECK (length(artifact_reference) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_task_artifacts_run
    ON ai_task_artifacts (ai_task_run_id);

CREATE TABLE IF NOT EXISTS ai_task_approvals (
    id TEXT PRIMARY KEY NOT NULL,
    ai_task_run_id TEXT NOT NULL REFERENCES ai_task_runs(id),
    reviewer_id TEXT,
    approval_status TEXT NOT NULL CHECK (approval_status IN (
        'pending', 'accepted', 'partial_accepted', 'rejected'
    )),
    review_comment TEXT,
    reviewed_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_ai_task_approvals_run
    ON ai_task_approvals (ai_task_run_id);

CREATE TABLE IF NOT EXISTS ai_tool_calls (
    id TEXT PRIMARY KEY NOT NULL,
    ai_task_run_id TEXT NOT NULL REFERENCES ai_task_runs(id),
    step_id TEXT REFERENCES ai_task_steps(id),
    tool_name TEXT NOT NULL,
    tool_source TEXT NOT NULL,
    tool_definition_version TEXT,
    call_arguments_summary TEXT,
    call_result_summary TEXT,
    call_status TEXT NOT NULL,
    error_code TEXT,
    error_message TEXT,
    started_at TEXT,
    completed_at TEXT,
    CHECK (length(tool_name) > 0),
    CHECK (length(tool_source) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_tool_calls_run
    ON ai_tool_calls (ai_task_run_id);

CREATE TABLE IF NOT EXISTS ai_usage_records (
    id TEXT PRIMARY KEY NOT NULL,
    ai_task_run_id TEXT NOT NULL REFERENCES ai_task_runs(id),
    provider_id TEXT,
    model_id TEXT,
    usage_source TEXT NOT NULL CHECK (usage_source IN ('provider_reported', 'estimated', 'unknown')),
    input_tokens INTEGER CHECK (input_tokens IS NULL OR input_tokens >= 0),
    output_tokens INTEGER CHECK (output_tokens IS NULL OR output_tokens >= 0),
    cached_input_tokens INTEGER CHECK (cached_input_tokens IS NULL OR cached_input_tokens >= 0),
    reasoning_tokens INTEGER CHECK (reasoning_tokens IS NULL OR reasoning_tokens >= 0),
    total_tokens INTEGER CHECK (total_tokens IS NULL OR total_tokens >= 0),
    estimated_cost_minor INTEGER CHECK (estimated_cost_minor IS NULL OR estimated_cost_minor >= 0),
    actual_cost_minor INTEGER CHECK (actual_cost_minor IS NULL OR actual_cost_minor >= 0),
    currency_code TEXT,
    pricing_snapshot_json TEXT,
    usage_status TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_ai_usage_records_provider_model
    ON ai_usage_records (provider_id, model_id, created_at);

CREATE TABLE IF NOT EXISTS ai_approvals (
    id TEXT PRIMARY KEY NOT NULL,
    task_id TEXT NOT NULL REFERENCES ai_tasks(id),
    task_run_id TEXT REFERENCES ai_task_runs(id),
    operation_type TEXT NOT NULL,
    target_object_type TEXT NOT NULL,
    target_object_id TEXT,
    proposed_change_reference TEXT,
    approval_status TEXT NOT NULL CHECK (approval_status IN (
        'pending', 'approved', 'rejected', 'expired', 'cancelled', 'destroyed'
    )),
    approver_id TEXT,
    approval_comment TEXT,
    approval_date TEXT NOT NULL,
    reviewed_at TEXT,
    approved_at TEXT,
    destroyed_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (length(operation_type) > 0),
    CHECK (length(target_object_type) > 0)
);

CREATE INDEX IF NOT EXISTS idx_ai_approvals_task
    ON ai_approvals (task_id);

CREATE INDEX IF NOT EXISTS idx_ai_approvals_status_date
    ON ai_approvals (approval_status, approval_date);
