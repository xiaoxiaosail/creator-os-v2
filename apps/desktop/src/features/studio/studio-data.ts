/**
 * 脚本与分镜中心数据约定（W5-05、docs/18 §2.2/§4.1 `/studio`、docs/19 §5.2、docs/02 CREA-003/004、docs/17 §5.3）。
 *
 * 本模块只做命令封装、展示层映射与定位路由构造：
 * - 查询经统一 IPC 客户端（useIpcQuery），不直连 invoke、不访问 SQLite / 文件系统 / 密钥；
 *   DTO 只引用 bindings 生成物，不自造字段；
 * - 状态 / 文案仅用于展示，业务口径以后端命令返回为准；
 * - 列表摘要未返回的字段（文案纯文本 / 版本号、分镜镜头计数）展示 `—`，不补 0、不造假。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type ProjectDto,
  type ScriptDto,
  type SortOrder,
  type StoryboardVersionDto,
} from "../../ipc/bindings";
import { queryListKey } from "../../shared/hooks";

/** 分页大小（与列表页 Pagination 对齐；大列表翻页加载，避免一次性拉取）。 */
export const LIST_PAGE_SIZE = 20;
/** 下拉选项一次拉取上限。 */
const OPTION_PAGE_SIZE = 100;

type BadgeVariant = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

// ---------------------------------------------------------------------------
// 筛选条件与 Query key
// ---------------------------------------------------------------------------

/** 文案筛选（docs/17 §5.3 `script_list`；命令仅支持项目过滤，状态为前端展示层过滤）。 */
export interface ScriptFilters {
  projectId: string | null;
  status: string | null;
}

export const EMPTY_SCRIPT_FILTERS: ScriptFilters = { projectId: null, status: null };

/** 分镜筛选（`storyboard_list`；命令仅支持项目过滤，状态为前端展示层过滤）。 */
export interface StoryboardFilters {
  projectId: string | null;
  status: string | null;
}

export const EMPTY_STORYBOARD_FILTERS: StoryboardFilters = { projectId: null, status: null };

/** Query key 前缀（约定 `[模块, 资源, …]`，docs/06 §4.4、M0-F-07）。 */
export const STUDIO_KEYS: {
  scripts: (filters: ScriptFilters) => QueryKey;
  storyboards: (filters: StoryboardFilters) => QueryKey;
  projectOptions: QueryKey;
} = {
  scripts: (filters) =>
    queryListKey("studio", "scripts", { projectId: filters.projectId, status: filters.status }),
  storyboards: (filters) =>
    queryListKey("studio", "storyboards", { projectId: filters.projectId, status: filters.status }),
  projectOptions: queryListKey("studio", "project-options"),
};

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

export function fetchScripts(filters: ScriptFilters, page: number) {
  return commands.scriptList({
    page,
    page_size: LIST_PAGE_SIZE,
    project_id: filters.projectId,
    sort_by: "updated_at",
    sort_order: "desc" satisfies SortOrder,
  });
}

export function fetchStoryboards(filters: StoryboardFilters, page: number) {
  return commands.storyboardList({
    page,
    page_size: LIST_PAGE_SIZE,
    project_id: filters.projectId,
    sort_by: "updated_at",
    sort_order: "desc" satisfies SortOrder,
  });
}

/** 项目下拉选项（跨项目列表的项目过滤与名称解析）。 */
export function fetchProjectOptions() {
  return commands.projectList({ page: 1, page_size: OPTION_PAGE_SIZE });
}

// ---------------------------------------------------------------------------
// 展示层状态元数据（对齐迁移枚举；未注册码回退中性并保留原文案）
// ---------------------------------------------------------------------------

/** 文案 / 分镜状态（迁移 `scripts.script_status`、`storyboard_versions.storyboard_status`，docs/04 §5.6）。 */
const STATUS_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  draft: { label: "草稿", variant: "info" },
  approved: { label: "已通过", variant: "success" },
};

export function statusDefinition(status: string): { label: string; variant: BadgeVariant } {
  return STATUS_META[status] ?? { label: status, variant: "neutral" };
}

/** 状态筛选选项（未登记状态不进选项）。 */
export const STATUS_OPTIONS: { value: string; label: string }[] = Object.entries(STATUS_META).map(
  ([value, meta]) => ({ value, label: meta.label }),
);

// ---------------------------------------------------------------------------
// 映射与回退
// ---------------------------------------------------------------------------

/** 项目 id → 名称映射；未解析回退空值，不渲染原始 id。 */
export function projectNameMap(projects: ProjectDto[]): ReadonlyMap<string, string> {
  return new Map(projects.map((project) => [project.id, project.project_name]));
}

/** 空文本回退展示（可选字段为 null / 空串时展示 —）。 */
export function fallbackText(value: string | null | undefined): string {
  const trimmed = value?.trim();
  return trimmed ? trimmed : "—";
}

/** 字数：列表摘要不带 plain_text，缺失时展示 —，不按 0 计。 */
export function plainTextCount(text: string | null | undefined): string {
  if (text == null) return "—";
  return String([...text.trim()].length);
}

/** 分镜总时长（毫秒 → 秒）；缺失展示 —。 */
export function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return "—";
  const seconds = Math.round(ms / 1000);
  return `${seconds}s`;
}

/** 定位到项目工作台文案阶段并聚焦当前版本（docs/18 §3.1 `focus=script_version:<id>`）。 */
export function scriptStageHref(projectId: string, versionId: string | null | undefined): string {
  const base = `/projects/${projectId}/script`;
  return versionId ? `${base}?focus=script_version:${versionId}` : base;
}

/** 定位到项目工作台分镜版本（docs/18 §3.1 `focus=storyboard_version:<id>`）。 */
export function storyboardStageHref(projectId: string, versionId: string): string {
  return `/projects/${projectId}/storyboard?focus=storyboard_version:${versionId}`;
}

export type { ProjectDto, ScriptDto, StoryboardVersionDto };
