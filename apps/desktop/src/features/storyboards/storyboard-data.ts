/**
 * 分镜阶段数据约定（W5-08、docs/03 §4.8、docs/05 §7.8、docs/19 §3.2.4）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、不访问 SQLite / 文件系统；
 * - DTO 只引用 bindings 生成物，不自造字段；状态 / 来源文案仅用于展示，业务口径以后端命令返回为准。
 */

import type { QueryKey } from "@tanstack/react-query";
import { commands, type StoryboardShotDto, type StoryboardVersionDto } from "../../ipc/bindings";
import { queryDetailKey, queryListKey, querySubResourceKey } from "../../shared/hooks";

/** 列表分页大小（分镜单项目版本，取首屏即可）。 */
const LIST_PAGE_SIZE = 50;

export const STORYBOARD_KEYS = {
  versions: (projectId: string): QueryKey => queryListKey("storyboards", "versions", { projectId }),
  version: (versionId: string): QueryKey => queryDetailKey("storyboards", "version", versionId),
  shots: (versionId: string): QueryKey => querySubResourceKey("storyboards", "version", versionId, "shots"),
};

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

export function fetchVersionsByProject(projectId: string) {
  return commands.storyboardList({ project_id: projectId, page: 1, page_size: LIST_PAGE_SIZE });
}

export function fetchVersion(versionId: string) {
  return commands.storyboardGet(versionId);
}

export function createStoryboard(payload: Parameters<typeof commands.storyboardCreate>[0]) {
  return commands.storyboardCreate(payload);
}

export function createVersion(payload: Parameters<typeof commands.storyboardVersionCreate>[0]) {
  return commands.storyboardVersionCreate(payload);
}

export function createShot(payload: Parameters<typeof commands.storyboardShotCreate>[0]) {
  return commands.storyboardShotCreate(payload);
}

export function updateShot(payload: Parameters<typeof commands.storyboardShotUpdate>[0]) {
  return commands.storyboardShotUpdate(payload);
}

export function deleteShot(payload: Parameters<typeof commands.storyboardShotDelete>[0]) {
  return commands.storyboardShotDelete(payload);
}

export function reorderShots(payload: Parameters<typeof commands.storyboardShotReorder>[0]) {
  return commands.storyboardShotReorder(payload);
}

export function addShotAsset(payload: Parameters<typeof commands.storyboardShotAssetAdd>[0]) {
  return commands.storyboardShotAssetAdd(payload);
}

export function removeShotAsset(id: string) {
  return commands.storyboardShotAssetRemove(id);
}

// ---------------------------------------------------------------------------
// 展示层映射（未登记枚举回退中性并保留原文案）
// ---------------------------------------------------------------------------

/** 景别选项（docs/19 §3.2.4 分镜表；未登记景别不进选项，由后端自由文本保留）。 */
export const SHOT_SIZE_OPTIONS: { value: string; label: string }[] = [
  { value: "全景", label: "全景" },
  { value: "远景", label: "远景" },
  { value: "中景", label: "中景" },
  { value: "近景", label: "近景" },
  { value: "特写", label: "特写" },
];

/** 运镜选项（docs/19 §3.2.4；未登记运镜不进选项）。 */
export const CAMERA_MOVE_OPTIONS: { value: string; label: string }[] = [
  { value: "固定", label: "固定" },
  { value: "推", label: "推" },
  { value: "拉", label: "拉" },
  { value: "摇", label: "摇" },
  { value: "移", label: "移" },
  { value: "跟", label: "跟" },
  { value: "升降", label: "升降" },
  { value: "环绕", label: "环绕" },
];

/** 总时长：各镜头时长求和；时长缺失的镜头不补 0，全部缺失返回 null（前端展示 —）。 */
export function totalDuration(shots: StoryboardShotDto[]): number | null {
  const known = shots
    .map((shot) => shot.duration_ms ?? null)
    .filter((value): value is number => value !== null);
  if (known.length === 0) return null;
  return known.reduce((acc, value) => acc + value, 0);
}

/** 分镜版本状态（迁移 `storyboards.storyboard_status`：draft / approved）。 */
export function storyboardStatusLabel(status: string | null | undefined): string {
  if (status === "approved") return "已通过";
  if (status === "draft") return "草稿";
  return status || "—";
}

/** 镜头素材用途类型（后端自由文本；未登记回退“参考素材”）。 */
export function usageTypeLabel(usageType: string | null | undefined): string {
  return usageType?.trim() || "参考素材";
}

export type { StoryboardShotDto, StoryboardVersionDto };
