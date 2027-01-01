/**
 * 选题中心数据约定（W5-02、docs/02 CREA-001/002、docs/17 §5.2、docs/18 §2.2）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：查询经统一 IPC 封装（useIpcQuery），
 * 不在前端直连 invoke / 数据库 / 文件系统；DTO 只引用 bindings 生成物，不自造字段。
 * 状态 / 优先级文案仅用于展示，业务规则以后端命令返回为准。
 */

import {
  commands,
  type AccountDto,
  type InspirationDto,
  type ListAccountsQuery_Deserialize,
  type ListInspirationsQuery_Deserialize,
  type ListTopicsQuery_Deserialize,
  type PlatformDto,
  type TopicDto,
} from "../../ipc/bindings";
import type { QueryKey } from "@tanstack/react-query";
import { queryDetailKey, queryListKey } from "../../shared/hooks";
import type { BadgeProps } from "../../shared/ui";

/** 列表分页大小（与 PageResult 对齐；深翻页由 Pagination 承担）。 */
export const TOPIC_PAGE_SIZE = 20;

/** Query key 前缀（约定 `[模块, 资源, …]`，M0-F-07、docs/06 §4.4）。 */
export const TOPIC_KEYS = {
  topics: (params?: Record<string, unknown>): QueryKey => queryListKey("topics", "topics", params),
  inspirations: (params?: Record<string, unknown>): QueryKey =>
    queryListKey("topics", "inspirations", params),
  topicDetail: (id: string): QueryKey => queryDetailKey("topics", "topics", id),
  inspirationDetail: (id: string): QueryKey => queryDetailKey("topics", "inspirations", id),
  accounts: (): QueryKey => queryListKey("topics", "accounts"),
  platforms: (): QueryKey => queryListKey("topics", "platforms"),
};

/** 变更成功后失效的查询前缀（选题 / 灵感列表与详情、工作台概览）。 */
export const INVALIDATION_PREFIXES: readonly QueryKey[] = [["topics"], ["dashboard"]];

/** 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。 */
export function fetchTopics(query: ListTopicsQuery_Deserialize) {
  return commands.topicList(query);
}

export function fetchInspirations(query: ListInspirationsQuery_Deserialize) {
  return commands.inspirationList(query);
}

export function fetchTopic(id: string) {
  return commands.topicGet(id);
}

export function fetchInspiration(id: string) {
  return commands.inspirationGet(id);
}

export function fetchAccounts(query: ListAccountsQuery_Deserialize) {
  return commands.accountList(query);
}

export function fetchPlatforms() {
  return commands.platformList();
}

/** 选题状态展示元数据（对齐 docs/03 §5.2 八态；展示层映射，未知码回退中性并保留原文案）。 */
export const TOPIC_STATUS_META: Readonly<
  Record<string, { label: string; variant: NonNullable<BadgeProps["variant"]> }>
> = {
  inspiration_collecting: { label: "灵感收集", variant: "info" },
  pending_filtering: { label: "待筛选", variant: "neutral" },
  pending_research: { label: "待研究", variant: "primary" },
  researching: { label: "研究中", variant: "primary" },
  pending_project: { label: "待立项", variant: "warning" },
  approved: { label: "已立项", variant: "success" },
  deferred: { label: "暂缓", variant: "neutral" },
  abandoned: { label: "已放弃", variant: "danger" },
};

/** 选题终态（docs/03 §5.2、topic_service：终态不可再编辑）。 */
export const TERMINAL_TOPIC_STATUSES: ReadonlySet<string> = new Set(["deferred", "abandoned"]);

/** 优先级展示元数据（后端为自由文本，前端仅对 high/medium/low 做归一展示，其余回退原值）。 */
export const PRIORITY_META: Readonly<
  Record<string, { label: string; variant: NonNullable<BadgeProps["variant"]> }>
> = {
  high: { label: "高", variant: "danger" },
  medium: { label: "中", variant: "warning" },
  low: { label: "低", variant: "neutral" },
};

export function topicStatusDefinition(status: string): { label: string; variant: NonNullable<BadgeProps["variant"]> } {
  return TOPIC_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function topicStatusLabel(status: string): string {
  return topicStatusDefinition(status).label;
}

export function priorityDefinition(priority: string | null | undefined): {
  label: string;
  variant: NonNullable<BadgeProps["variant"]>;
} | null {
  if (!priority || !priority.trim()) return null;
  const normalized = priority.trim().toLowerCase();
  return PRIORITY_META[normalized] ?? { label: priority.trim(), variant: "neutral" };
}

export function isTerminalTopic(status: string): boolean {
  return TERMINAL_TOPIC_STATUSES.has(status);
}

/** 空值展示占位；缺失字段显示 —，不用 0 或假值填充（docs/05 §10.6）。 */
export function fallbackText(value: string | null | undefined): string {
  return value && value.trim().length > 0 ? value.trim() : "—";
}

/** 选题当前页客户端关键词过滤（后端无关键词搜索命令；仅过滤已取页）。 */
export function topicMatchesQuery(topic: TopicDto, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return [topic.title, topic.core_angle, topic.target_audience, topic.content_type, topic.priority]
    .filter((value): value is string => Boolean(value))
    .some((value) => value.toLowerCase().includes(q));
}

/** 灵感当前页客户端关键词过滤（后端无关键词搜索命令；仅过滤已取页）。 */
export function inspirationMatchesQuery(inspiration: InspirationDto, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return [inspiration.title, inspiration.content, inspiration.source_type, inspiration.source_url]
    .filter((value): value is string => Boolean(value))
    .some((value) => value.toLowerCase().includes(q));
}

export type { AccountDto, InspirationDto, PlatformDto, TopicDto };
