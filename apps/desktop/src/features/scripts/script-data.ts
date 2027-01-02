/**
 * 文案阶段数据约定（W5-07、docs/18 §3.1 `/projects/:projectId/script`、docs/05 §7.4/§7.6、docs/17 §5.3）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、不访问 SQLite / 文件系统；
 * - DTO 只引用 bindings 生成物，不自造字段；状态 / 来源文案仅用于展示，业务口径以后端命令返回为准。
 */

import type { QueryKey } from "@tanstack/react-query";
import { commands, type ScriptDto, type ScriptVersionDto } from "../../ipc/bindings";
import { queryDetailKey, queryListKey, querySubResourceKey } from "../../shared/hooks";

/** 列表分页大小（文案阶段单项目文案，取首条即可）。 */
const LOOKUP_PAGE_SIZE = 1;

export const SCRIPT_KEYS = {
  detail: (id: string): QueryKey => queryDetailKey("scripts", "detail", id),
  versions: (scriptId: string): QueryKey =>
    querySubResourceKey("scripts", "detail", scriptId, "versions"),
  version: (versionId: string): QueryKey => ["scripts", "version", versionId],
  compare: (scriptId: string, sourceId: string, targetId: string): QueryKey =>
    queryListKey("scripts", "compare", { scriptId, sourceId, targetId }),
};

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

export function fetchScript(id: string): Promise<ScriptDto> {
  return commands.scriptGet(id);
}

/** 按项目定位文案聚合根；项目下暂无文案时返回 null（前端走空态创建入口）。 */
export async function fetchScriptByProject(projectId: string): Promise<ScriptDto | null> {
  const result = await commands.scriptList({
    project_id: projectId,
    page: 1,
    page_size: LOOKUP_PAGE_SIZE,
  });
  return result.items[0] ?? null;
}

export function fetchVersion(versionId: string): Promise<ScriptVersionDto> {
  return commands.scriptVersionGet(versionId);
}

export function fetchVersions(scriptId: string): Promise<ScriptVersionDto[]> {
  return commands.scriptVersionList(scriptId);
}

export function compareVersions(scriptId: string, sourceId: string, targetId: string) {
  return commands.scriptVersionCompare({
    script_id: scriptId,
    source_version_id: sourceId,
    target_version_id: targetId,
  });
}

export function restoreVersion(id: string, sourceVersionId: string) {
  return commands.scriptVersionRestore({ id, source_version_id: sourceVersionId });
}

// ---------------------------------------------------------------------------
// 展示层映射（不注册 shared StatusBadge；未登记枚举回退中性并保留原文案）
// ---------------------------------------------------------------------------

/** 版本来源（迁移 `script_versions.version_source`：manual / ai / restore）。 */
const SOURCE_META: Readonly<Record<string, string>> = {
  manual: "人工",
  ai: "AI",
  restore: "恢复",
};

export function versionSourceLabel(source: string | null | undefined): string {
  return SOURCE_META[source ?? ""] ?? (source || "—");
}

/** 文案聚合根状态（迁移 `scripts.script_status`：draft / approved）。 */
export function scriptStatusLabel(status: string | null | undefined): string {
  if (status === "approved") return "已通过";
  if (status === "draft") return "草稿";
  return status || "—";
}

export type { ScriptDto, ScriptVersionDto };
