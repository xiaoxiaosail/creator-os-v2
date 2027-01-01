/**
 * 工作台数据约定（W4-04、docs/03 §3.2、docs/02 CORE-001、docs/18 §2.2）。
 *
 * 本模块只做命令封装与展示层映射：查询经统一 IPC 客户端（useIpcQuery），
 * 不在前端直连数据库 / 文件系统，不手写与后端不一致的 DTO；状态文案与分组
 * 仅用于展示，业务规则以后端命令返回为准。
 */

import {
  commands,
  type AccountDto,
  type BootstrapPayload,
  type NotificationEntry,
  type ProjectDto,
} from "../../ipc/bindings";
import type { QueryKey } from "@tanstack/react-query";
import { queryListKey } from "../../shared/hooks";

/** Query key 前缀（约定 `[模块, 资源, …]`，docs/06 §4.4、M0-F-07）。 */
export const DASHBOARD_KEYS = {
  projects: queryListKey("dashboard", "projects"),
  notifications: queryListKey("dashboard", "notifications"),
  accounts: queryListKey("dashboard", "accounts"),
  bootstrap: queryListKey("dashboard", "bootstrap"),
} satisfies Record<string, QueryKey>;

/** 分页默认值：工作台首屏只取首屏条目，深翻页由对应业务列表页承担。 */
const FIRST_PAGE = { page: 1, page_size: 50 } as const;
const NOTIFICATION_PAGE = { page: 1, page_size: 6 } as const;

/** 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。 */
export function fetchProjects() {
  return commands.projectList({ ...FIRST_PAGE });
}

export function fetchNotifications() {
  return commands.notificationList({ ...NOTIFICATION_PAGE }, null);
}

export function fetchAccounts() {
  return commands.accountList({ ...FIRST_PAGE });
}

export function fetchBootstrap() {
  return commands.appBootstrap();
}

/** 项目工作流状态展示元数据（对齐迁移 0101 `project_status` 枚举；展示层映射）。 */
export const PROJECT_STATUS_META: Readonly<Record<string, { label: string; group: "workflow" | "other" }>> = {
  inspiration: { label: "灵感待筛选", group: "workflow" },
  pending_planning: { label: "选题待研究", group: "workflow" },
  researching: { label: "研究中", group: "other" },
  scripting: { label: "文案待完成", group: "workflow" },
  storyboarding: { label: "分镜待完成", group: "workflow" },
  pending_review: { label: "待审核", group: "other" },
  pending_shoot: { label: "待拍摄", group: "workflow" },
  shooting: { label: "拍摄中", group: "other" },
  editing: { label: "待剪辑", group: "workflow" },
  pending_publish: { label: "待发布", group: "workflow" },
  published: { label: "已发布", group: "other" },
  reviewing: { label: "待复盘", group: "workflow" },
  archived: { label: "已归档", group: "other" },
  paused: { label: "已暂停", group: "other" },
  abandoned: { label: "已放弃", group: "other" },
};

/** 创作进度 buckets 顺序（docs/03 §3.2 C：工作流状态统计，不是质量评价）。 */
export const PROGRESS_BUCKETS: readonly string[] = [
  "inspiration",
  "pending_planning",
  "scripting",
  "storyboarding",
  "pending_shoot",
  "editing",
  "pending_publish",
  "reviewing",
];

export function projectStatusLabel(status: string): string {
  return PROJECT_STATUS_META[status]?.label ?? status;
}

/** 账号 id → 名称映射；未解析到的账号在展示层回退空值，不渲染原始 id。 */
export function accountNameMap(accounts: AccountDto[]): ReadonlyMap<string, string> {
  return new Map(accounts.map((account) => [account.id, account.name]));
}

/**
 * 通知 → 目标路由（docs/18 §2.3、docs/05 §10.8：单击通知进入对应对象）。
 * 未知对象类型 / 缺 id 时返回 null，条目不可跳转，不猜测路由。
 */
export function notificationTargetRoute(notification: NotificationEntry): string | null {
  const objectId = notification.related_object_id;
  if (!objectId) return null;
  switch (notification.related_object_type) {
    case "project":
      return `/projects/${objectId}/overview`;
    case "topic":
      return `/topics/${objectId}`;
    case "ai_task":
      return `/ai/tasks/${objectId}`;
    case "research_task":
      return `/research/tasks/${objectId}`;
    default:
      return null;
  }
}

export type { ProjectDto, NotificationEntry, AccountDto, BootstrapPayload };
