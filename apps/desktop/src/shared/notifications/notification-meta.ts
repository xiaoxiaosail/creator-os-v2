/**
 * 通知展示与深链路由映射（docs/05 §10.8、docs/18 §2.3）。
 *
 * 后端 `notification_type` / `related_object_type` 为自由文本（docs/04 §notifications）；
 * 前端只按已知前缀做保守归类与跳转，未登记类型回退到「通知」标签且不跳转，
 * 不在前端推断业务规则。
 */

import type { NotificationEntry } from "../../ipc/bindings";

export type NotificationBadgeVariant =
  | "neutral"
  | "primary"
  | "success"
  | "warning"
  | "danger"
  | "info";

interface TypeMeta {
  label: string;
  variant: NotificationBadgeVariant;
}

/** 类型前缀 → 中文标签 / 徽标；按数组顺序首个命中生效，未登记回退中性。 */
const TYPE_RULES: ReadonlyArray<[RegExp, string, NotificationBadgeVariant]> = [
  [/approval/i, "审批", "warning"],
  [/fail|error|offline|corrupt/i, "异常", "danger"],
  [/ai_task|task/i, "AI 任务", "info"],
  [/asset|import/i, "素材", "primary"],
  [/backup|restore/i, "备份恢复", "info"],
  [/save/i, "保存", "warning"],
  [/system/i, "系统", "neutral"],
];

const FALLBACK_META: TypeMeta = { label: "通知", variant: "neutral" };

/** 通知类型 → 标签与徽标（状态不只靠颜色：同时带图标语义与文案）。 */
export function notificationTypeMeta(type: string | null | undefined): TypeMeta {
  if (!type) return FALLBACK_META;
  for (const [pattern, label, variant] of TYPE_RULES) {
    if (pattern.test(type)) return { label, variant };
  }
  return FALLBACK_META;
}

/**
 * 通知关联对象 → 前端路由（docs/18 §3）。
 * 未登记对象类型或缺少对象 ID 时返回 `null`：只标记已读，不跳转。
 */
export function notificationRoute(notification: NotificationEntry): string | null {
  const relatedId = notification.related_object_id?.trim();
  const relatedType = notification.related_object_type?.trim();
  if (!relatedId || !relatedType) return null;

  switch (relatedType) {
    case "project":
      return `/projects/${relatedId}`;
    case "asset":
      return `/assets/${relatedId}`;
    case "research_task":
      return `/research/tasks/${relatedId}`;
    case "research_report":
      return `/research/reports/${relatedId}`;
    case "ai_task":
      return `/ai/tasks/${relatedId}`;
    case "approval":
      return "/ai";
    case "backup":
      return "/settings/backups";
    default:
      return null;
  }
}
