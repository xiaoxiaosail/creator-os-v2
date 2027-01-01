/**
 * 系统管理数据约定（W4-08、docs/17 §5.1/§5.5、docs/02 SYS-001~004、docs/18 §4.3）。
 *
 * 本模块只做命令封装、展示层映射与表单归一：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、
 *   不访问 SQLite / 文件系统 / 密钥；DTO 只引用 bindings 生成物，不自造字段；
 * - 状态 / 文案仅用于展示，业务规则以后端命令返回为准；null 缺失值展示 —，不用 0 或假值填充。
 */

import type { QueryKey } from "@tanstack/react-query";
import { commands, type BackupCreateInput } from "../../ipc/bindings";
import { queryListKey } from "../../shared/hooks";

/** 列表分页大小（与表格分页对齐；大列表翻页加载，避免一次性拉取）。 */
export const SYSTEM_PAGE_SIZE = 20;

/** Query key 约定（docs/06 §4.4、M0-F-07）：`[system, 资源, …]`。 */
export const SYSTEM_KEYS = {
  settings: queryListKey("system", "settings"),
  logs: (level: string | null, page: number): QueryKey =>
    queryListKey("system", "logs", { level, page }),
  audit: (resourceType: string | null, actionType: string | null, page: number): QueryKey =>
    queryListKey("system", "audit", { resourceType, actionType, page }),
  health: queryListKey("system", "health"),
  database: queryListKey("system", "database"),
  migrations: (page: number): QueryKey => queryListKey("system", "migrations", { page }),
  backups: (page: number): QueryKey => queryListKey("system", "backups", { page }),
  /** 备份列表缓存前缀（失效用，覆盖全部分页）。 */
  backupsList: ["system", "backups"],
  restorePreview: (id: string): QueryKey => ["system", "backups", "preview", id],
  storageRoots: queryListKey("system", "storage-roots"),
  bootstrap: queryListKey("system", "bootstrap"),
  mcpAudit: (page: number): QueryKey =>
    queryListKey("system", "audit", { resourceType: "mcp_tool", page }),
};

const pageRequest = (page: number) => ({ page, page_size: SYSTEM_PAGE_SIZE });

/** 读取全部非敏感系统设置（`settings_get`，不含凭据明文）。 */
export function fetchSettings() {
  return commands.settingsGet();
}

/** 批量更新系统设置（`settings_update`；凭据类键由后端拒绝）。 */
export function updateSettings(items: { key: string; value: unknown }[]) {
  return commands.settingsUpdate({ settings: items });
}

/** 系统日志分页（`system_log_list`，可选级别筛选）。 */
export function fetchLogs(page: number, level: string | null) {
  return commands.systemLogList(pageRequest(page), level);
}

/** 操作审计分页（`audit_log_list`，可选资源 / 动作类型筛选）。 */
export function fetchAudit(page: number, resourceType: string | null, actionType: string | null) {
  return commands.auditLogList(pageRequest(page), resourceType, actionType);
}

/** 5 项健康快照（`app_health_get`；未实现检查项返回 disabled + 原因）。 */
export function fetchHealth() {
  return commands.appHealthGet();
}

/** 数据库只读状态摘要（`database_status_get`；不返回文件路径）。 */
export function fetchDatabaseStatus() {
  return commands.databaseStatusGet();
}

/** 迁移记录分页（`database_migration_list`）。 */
export function fetchMigrations(page: number) {
  return commands.databaseMigrationList(pageRequest(page));
}

/** 备份记录分页（`backup_list`，最新优先）。 */
export function fetchBackups(page: number) {
  return commands.backupList(pageRequest(page));
}

/** 创建备份（`backup_create`）。 */
export function createBackup(input: BackupCreateInput) {
  return commands.backupCreate(input);
}

/** 恢复预演：将被替换对象与风险提示（`restore_preview`）。 */
export function fetchRestorePreview(backupId: string) {
  return commands.restorePreview(backupId);
}

/** 执行恢复（`restore_execute`；恢复前自动备份当前状态）。 */
export function executeRestore(backupId: string) {
  return commands.restoreExecute(backupId);
}

/** 存储根分页列表（`storage_root_list`）。 */
export function fetchStorageRoots() {
  return commands.storageRootList({ page: 1, page_size: 100 });
}

/** 存储根连接测试（`storage_root_test`；成功 online，失败 offline + last_error）。 */
export function testStorageRoot(id: string) {
  return commands.storageRootTest({ id });
}

/** 启动摘要（`app_bootstrap`：版本 / 数据库状态 / 未读数）。 */
export function fetchBootstrap() {
  return commands.appBootstrap();
}

/* ---------- 展示层映射（仅用于文案 / 徽标颜色，业务状态以后端返回为准） ---------- */

export type HealthTone = "success" | "warning" | "danger" | "neutral" | "primary";

export const STORAGE_TYPE_META: Readonly<Record<string, string>> = {
  local: "本地",
  nas: "NAS",
};

export function storageTypeLabel(type: string | null | undefined): string {
  return STORAGE_TYPE_META[type ?? ""] ?? type ?? "—";
}

export const STORAGE_STATUS_META: Readonly<Record<string, { badge: string; label: string }>> = {
  online: { badge: "storage_online", label: "在线" },
  offline: { badge: "storage_offline", label: "离线" },
};

export function storageStatusMeta(status: string | null | undefined): { badge: string; label: string } {
  return STORAGE_STATUS_META[status ?? ""] ?? { badge: "storage_offline", label: status ?? "—" };
}

export const HEALTH_STATUS_META: Readonly<Record<string, { tone: HealthTone; label: string }>> = {
  healthy: { tone: "success", label: "健康" },
  degraded: { tone: "warning", label: "降级" },
  unreachable: { tone: "danger", label: "不可达" },
  disabled: { tone: "neutral", label: "未启用" },
};

export function healthStatusMeta(status: string | null | undefined): { tone: HealthTone; label: string } {
  return HEALTH_STATUS_META[status ?? ""] ?? { tone: "neutral", label: status ?? "—" };
}

export const HEALTH_ITEM_LABELS: Readonly<Record<string, string>> = {
  db: "数据库",
  nas: "存储 / NAS",
  background_jobs: "后台任务",
  mcp: "MCP 服务",
  ai_provider: "AI 服务商",
};

export function healthItemLabel(name: string): string {
  return HEALTH_ITEM_LABELS[name] ?? name;
}

export const BACKUP_STATUS_META: Readonly<Record<string, { tone: HealthTone; label: string }>> = {
  pending: { tone: "warning", label: "排队中" },
  running: { tone: "primary", label: "进行中" },
  completed: { tone: "success", label: "已完成" },
  verified: { tone: "success", label: "已校验" },
  failed: { tone: "danger", label: "失败" },
};

export function backupStatusMeta(status: string | null | undefined): { tone: HealthTone; label: string } {
  return BACKUP_STATUS_META[status ?? ""] ?? { tone: "neutral", label: status ?? "—" };
}

export const BACKUP_SCOPE_META: Readonly<Record<string, string>> = {
  database_and_assets: "数据库与素材",
  database_only: "仅数据库",
  assets_only: "仅素材",
};

export function backupScopeLabel(scope: string | null | undefined): string {
  return BACKUP_SCOPE_META[scope ?? ""] ?? scope ?? "—";
}

export const BACKUP_SCOPE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
  { value: "database_and_assets", label: "数据库与素材" },
  { value: "database_only", label: "仅数据库" },
  { value: "assets_only", label: "仅素材" },
];

export const LOG_LEVEL_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
  { value: "debug", label: "Debug" },
  { value: "info", label: "Info" },
  { value: "warn", label: "Warn" },
  { value: "error", label: "Error" },
];

/** 操作审计结果状态展示映射（成功 / 失败 / 中性，未登记状态回退中性并保留原文案）。 */
export function operationStatusMeta(status: string | null | undefined): { tone: HealthTone; label: string } {
  const value = status ?? "";
  if (["success", "ok", "approved", "completed"].includes(value)) {
    return { tone: "success", label: value || "—" };
  }
  if (["failed", "error", "rejected"].includes(value)) {
    return { tone: "danger", label: value || "—" };
  }
  return { tone: "neutral", label: value || "—" };
}

/** 字节大小归一化为可读文案；空值展示 —。 */
export function formatSize(bytes: number | null | undefined): string {
  if (bytes == null) return "—";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1024;
  let index = 0;
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024;
    index += 1;
  }
  return `${value.toFixed(1)} ${units[index]}`;
}
