-- 0008_audit_log_trace_id.sql
-- 审计记录补齐 trace_id 关联列（shared::audit::AuditEntry.trace_id，docs/17 §3.2 链路追踪）。
-- 0002 建表时未包含该列；此处以追加列方式补齐，不修改已合并迁移。

ALTER TABLE audit_logs ADD COLUMN trace_id TEXT;

CREATE INDEX IF NOT EXISTS idx_audit_logs_trace_id
    ON audit_logs (trace_id);
