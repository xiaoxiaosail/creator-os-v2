/**
 * 项目工作台框架数据约定（W4-06、docs/03 §4.3、docs/18 §3.2、docs/19 §3.2）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、
 *   不访问 SQLite / 文件系统 / 密钥；DTO 只引用 bindings 生成物，不自造字段；
 * - 状态 / 阶段文案仅用于展示，业务规则以后端命令返回为准；
 * - 状态 / 账号 / 平台映射复用 features/projects/project-data，不在框架层重复定义
 *   （W11-PR31-01 跟踪项：状态文案映射收口，避免平行维护）。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type AccountDto,
  type PlatformDto,
  type ProjectDto,
} from "../../ipc/bindings";
import { PROJECT_STAGES } from "../../app/projectStages";
import { queryDetailKey, querySubResourceKey } from "../../shared/hooks";
import {
  PROJECT_KEYS,
  platformNameMap,
  stageTitle,
} from "../../features/projects/project-data";

/** UUID 格式校验（docs/18 §1.2：路由参数 :projectId 为 UUID，非法参数按不存在处理）。 */
const UUID_PATTERN =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** Query key（约定 `[模块, 资源, …]`，docs/06 §4.4、M0-F-07）。 */
export const WORKSPACE_KEYS = {
  detail: (id: string): QueryKey => queryDetailKey("projects", "workspace", id),
  account: (id: string): QueryKey =>
    querySubResourceKey("projects", "workspace", id, "account"),
  /** 平台字典与列表页共用缓存前缀，避免重复拉取。 */
  platforms: PROJECT_KEYS.platforms,
};

/** 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。 */
export function fetchProject(id: string): Promise<ProjectDto> {
  return commands.projectGet(id);
}

export function fetchAccount(id: string): Promise<AccountDto> {
  return commands.accountGet(id);
}

export function fetchPlatforms(): Promise<PlatformDto[]> {
  return commands.platformList();
}

/** 路由参数是否为合法 UUID；非法参数不发起 IPC 请求。 */
export function isValidProjectId(id: string | undefined): boolean {
  return typeof id === "string" && UUID_PATTERN.test(id);
}

/** 阶段条导航状态：已完成 / 进行中 / 未开始（展示层推导，不代表后端迁移规则）。 */
export type StageNavState = "done" | "current" | "upcoming";

export function stageNavState(currentStage: string | undefined, slug: string): StageNavState {
  const currentIndex = PROJECT_STAGES.findIndex((stage) => stage.slug === currentStage);
  const targetIndex = PROJECT_STAGES.findIndex((stage) => stage.slug === slug);
  if (currentIndex < 0 || targetIndex < 0) return "upcoming";
  if (targetIndex < currentIndex) return "done";
  if (targetIndex === currentIndex) return "current";
  return "upcoming";
}

/** 当前阶段的下一阶段 slug；已是末阶段（复盘归档）时返回 null，不展示推进操作。 */
export function nextStageSlug(currentStage: string): string | null {
  const currentIndex = PROJECT_STAGES.findIndex((stage) => stage.slug === currentStage);
  if (currentIndex < 0) return null;
  const next = PROJECT_STAGES[currentIndex + 1];
  return next ? next.slug : null;
}

/** 平台 id → 名称；未解析到时回退空值，不渲染原始 id。 */
export function resolvePlatformName(platforms: PlatformDto[], platformId: string): string {
  return platformNameMap(platforms).get(platformId) ?? "";
}

export { stageTitle };
export type { ProjectDto, AccountDto, PlatformDto };
