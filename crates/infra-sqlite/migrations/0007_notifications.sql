-- 0007_notifications.sql
-- 通知中心表（docs/04 V1.2 §notifications；PRD CORE-004）。
-- 一期为本地单用户；RBAC 上线后再补 recipient_user_id 外键（docs/04 §15.2）。

CREATE TABLE IF NOT EXISTS notifications (
    id TEXT PRIMARY KEY NOT NULL,
    recipient_user_id TEXT,
    notification_type TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    related_object_type TEXT,
    related_object_id TEXT,
    read_at TEXT,
    expires_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- 未读角标与按时间倒序的通知列表。
CREATE INDEX IF NOT EXISTS idx_notifications_read_at
    ON notifications (read_at, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_notifications_created_at
    ON notifications (created_at DESC);
