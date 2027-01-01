/**
 * 素材中心数据约定（W5-03、docs/18 §2.2 `/assets`、docs/19 §4.2、docs/02 ASSET-001/002、docs/17 §5.3）。
 *
 * 本模块只做命令封装、展示层映射与选项构造：
 * - 查询经统一 IPC 客户端（useIpcQuery / invokeCommand），不直连 invoke、不访问 SQLite / 文件系统 / 密钥；
 *   DTO 只引用 bindings 生成物，不自造字段；
 * - 状态 / 文案仅用于展示，业务口径以后端命令返回为准；
 * - DTO 未返回的字段展示 `—`，不补 0、不造假（docs/05 §10.4、docs/20 §6）。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type AssetDto,
  type ImportJobDto,
  type SortOrder,
  type StorageRootDto,
  type TagDto,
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

/** 素材筛选（docs/17 §5.3 `asset_list`：keyword / media_type / storage_status / tag_id / project_id）。 */
export interface AssetFilters {
  keyword: string | null;
  mediaType: string | null;
  storageStatus: string | null;
  tagId: string | null;
  projectId: string | null;
}

export const EMPTY_ASSET_FILTERS: AssetFilters = {
  keyword: null,
  mediaType: null,
  storageStatus: null,
  tagId: null,
  projectId: null,
};

/** 视图模式（docs/19 §4.2：网格 / 列表）。 */
export type ViewMode = "grid" | "list";

/** Query key 前缀（约定 `[模块, 资源, …]`，docs/06 §4.4、M0-F-07）。 */
export const ASSET_KEYS: {
  list: (filters: AssetFilters, page: number) => QueryKey;
  detail: (id: string) => QueryKey;
  locations: (id: string) => QueryKey;
  references: (id: string) => QueryKey;
  tagOptions: QueryKey;
  storageRoots: QueryKey;
  importJobs: (status: string | null, page: number) => QueryKey;
} = {
  list: (filters, page) =>
    queryListKey("assets", "list", {
      keyword: filters.keyword,
      mediaType: filters.mediaType,
      storageStatus: filters.storageStatus,
      tagId: filters.tagId,
      projectId: filters.projectId,
      page,
    }),
  detail: (id) => ["assets", "detail", id],
  locations: (id) => ["assets", "detail", id, "locations"],
  references: (id) => ["assets", "detail", id, "references"],
  tagOptions: ["assets", "tag-options"],
  storageRoots: ["assets", "storage-roots"],
  importJobs: (status, page) => queryListKey("assets", "import-jobs", { status, page }),
};

/** 素材 / 导入任务变更后需失效的查询前缀（前缀匹配）。 */
export const ASSET_INVALIDATION_PREFIXES: readonly QueryKey[] = [["assets"], ["assets", "import-jobs"]];

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

export function fetchAssets(filters: AssetFilters, page: number) {
  return commands.assetList({
    page,
    page_size: LIST_PAGE_SIZE,
    keyword: filters.keyword,
    media_type: filters.mediaType,
    storage_status: filters.storageStatus,
    tag_id: filters.tagId,
    project_id: filters.projectId,
    sort_by: "created_at",
    sort_order: "desc" satisfies SortOrder,
  });
}

export function fetchAssetDetail(id: string) {
  return commands.assetGet({ id });
}

export function fetchAssetLocations(id: string) {
  return commands.assetLocationList({ asset_id: id });
}

export function fetchAssetReferences(id: string) {
  return commands.assetReferences({ asset_id: id });
}

export function fetchTags() {
  return commands.tagList();
}

export function fetchStorageRoots() {
  return commands.storageRootList({ page: 1, page_size: OPTION_PAGE_SIZE });
}

export function fetchImportJobs(status: string | null, page: number) {
  return commands.assetImportList({
    page,
    page_size: LIST_PAGE_SIZE,
    status,
    sort_by: "created_at",
    sort_order: "desc" satisfies SortOrder,
  });
}

// ---------------------------------------------------------------------------
// 展示层状态元数据（对齐迁移枚举；未注册码回退中性并保留原文案）
// ---------------------------------------------------------------------------

/** 媒体类型（docs/04 §5.4 `assets.media_type`；九种取值，docs/02 ASSET-001）。 */
const MEDIA_TYPE_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  image: { label: "图片", variant: "primary" },
  video: { label: "视频", variant: "info" },
  audio: { label: "音频", variant: "warning" },
  pdf: { label: "PDF", variant: "neutral" },
  word: { label: "Word", variant: "neutral" },
  excel: { label: "Excel", variant: "neutral" },
  text: { label: "文本", variant: "neutral" },
  webpage: { label: "网页", variant: "neutral" },
  other: { label: "其他", variant: "neutral" },
};

/** 素材存储状态（docs/04 §5.4 `assets.storage_status`；派生自位置可用性）。 */
const STORAGE_STATUS_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  online: { label: "在线", variant: "success" },
  offline: { label: "离线", variant: "neutral" },
  pending_sync: { label: "待同步", variant: "warning" },
  path_invalid: { label: "缺失", variant: "danger" },
  migrating: { label: "迁移中", variant: "info" },
};

/** 导入任务状态（docs/04 §5.4 `file_import_jobs.import_status`；docs/05 §9.1 状态链路）。 */
const IMPORT_STATUS_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  pending: { label: "等待中", variant: "neutral" },
  copying: { label: "复制中", variant: "info" },
  verifying: { label: "校验中", variant: "info" },
  completed: { label: "已完成", variant: "success" },
  failed: { label: "失败", variant: "danger" },
  cancelled: { label: "已取消", variant: "neutral" },
};

/** 物理副本可用状态（available / unavailable，docs/04 §5.4 `asset_locations.availability_status`）。 */
const AVAILABILITY_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  available: { label: "可用", variant: "success" },
  unavailable: { label: "不可用", variant: "danger" },
};

function metaOf(map: Readonly<Record<string, { label: string; variant: BadgeVariant }>>, code: string | null | undefined) {
  const key = (code ?? "").trim();
  return map[key] ?? { label: key || "—", variant: "neutral" as BadgeVariant };
}

export function mediaTypeDefinition(code: string | null | undefined) {
  return metaOf(MEDIA_TYPE_META, code);
}

export function storageStatusDefinition(code: string | null | undefined) {
  return metaOf(STORAGE_STATUS_META, code);
}

export function importStatusDefinition(code: string | null | undefined) {
  return metaOf(IMPORT_STATUS_META, code);
}

export function availabilityDefinition(code: string | null | undefined) {
  return metaOf(AVAILABILITY_META, code);
}

/** 媒体类型筛选选项（未登记类型不进选项）。 */
export const MEDIA_TYPE_OPTIONS: { value: string; label: string }[] = Object.entries(MEDIA_TYPE_META).map(
  ([value, meta]) => ({ value, label: meta.label }),
);

/** 素材状态筛选选项。 */
export const STORAGE_STATUS_OPTIONS: { value: string; label: string }[] = Object.entries(
  STORAGE_STATUS_META,
).map(([value, meta]) => ({ value, label: meta.label }));

/** 导入任务状态筛选选项。 */
export const IMPORT_STATUS_OPTIONS: { value: string; label: string }[] = Object.entries(
  IMPORT_STATUS_META,
).map(([value, meta]) => ({ value, label: meta.label }));

// ---------------------------------------------------------------------------
// 映射与回退
// ---------------------------------------------------------------------------

/** 空文本回退展示（可选字段为 null / 空串时展示 —）。 */
export function fallbackText(value: string | null | undefined): string {
  const trimmed = value?.trim();
  return trimmed ? trimmed : "—";
}

/** 素材展示名：优先原始文件名，回退存储文件名；均为空展示 —。 */
export function assetTitle(asset: {
  original_file_name: string | null | undefined;
  file_name: string | null | undefined;
}): string {
  return fallbackText(asset.original_file_name?.trim() || asset.file_name);
}

/** 文件大小格式化（字节 → B/KB/MB/GB）；缺失展示 —，不按 0 计。 */
export function formatFileSize(bytes: number | null | undefined): string {
  if (bytes == null) return "—";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"] as const;
  let value = bytes / 1024;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  return `${value.toFixed(value >= 100 ? 0 : 1)} ${units[unitIndex]}`;
}

/** 时长（毫秒 → 秒 / 分秒）；缺失展示 —。 */
export function formatDurationMs(ms: number | null | undefined): string {
  if (ms == null) return "—";
  const totalSeconds = Math.round(ms / 1000);
  if (totalSeconds < 60) return `${totalSeconds}s`;
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return seconds > 0 ? `${minutes}m ${seconds}s` : `${minutes}m`;
}

/** 画面尺寸：宽 × 高；任一缺失展示 —。 */
export function dimensionLabel(asset: Pick<AssetDto, "width" | "height">): string {
  if (asset.width == null || asset.height == null) return "—";
  return `${asset.width} × ${asset.height}`;
}

/** 标签 id → 名称映射；未解析回退空值，不渲染原始 id。 */
export function tagNameMap(tags: Pick<TagDto, "id" | "tag_name">[]): ReadonlyMap<string, string> {
  return new Map(tags.map((tag) => [tag.id, tag.tag_name]));
}

/** 存储根 id → 名称映射。 */
export function storageRootNameMap(roots: Pick<StorageRootDto, "id" | "storage_name">[]): ReadonlyMap<string, string> {
  return new Map(roots.map((root) => [root.id, root.storage_name]));
}

/** 导入任务是否可取消（等待 / 复制 / 校验为进行中态；完成 / 失败 / 已取消为终态）。 */
export function isCancellableImport(status: string): boolean {
  return status === "pending" || status === "copying" || status === "verifying";
}

/** 失败任务可显式重试（docs/05 §9.1：failed 经重试回到 pending）。 */
export function isRetryableImport(status: string): boolean {
  return status === "failed";
}

export type { AssetDto, ImportJobDto, StorageRootDto, TagDto };
