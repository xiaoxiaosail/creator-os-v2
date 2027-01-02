/**
 * 运营分析中心数据约定（W7-03、docs/03 §5.8、docs/18 `/operations`、docs/17 §5.4、docs/20）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：查询经统一 IPC 封装（useIpcQuery），
 * 不在前端直连 invoke / 数据库 / 文件系统；DTO 只引用 bindings 生成物，不自造字段。
 *
 * 已知后端契约缺口（详见 feedback/W7-03.md 偏离申报）：
 * - 观测值按快照（snapshot_id）归集，未开放快照列表 / 观测全局列表命令；前端无法按内容、账号、
 *   时间线浏览互动 / 涨粉 / 转化指标，相关页签以显式空态与缺口说明呈现，不伪造指标趋势。
 * - 指标字典管理 / 导入预演无冻结命令；前端不提供字典维护入口，也不直连 invoke 自造命令。
 * - 报告创建命令已封装；报告表单上下文（账号 / 周期 / 类型）待后续卡开放后接入，本卡不提供新建表单。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type AnalyticsReportDto,
  type CreateObservationPayload_Deserialize,
  type CreatePublishRecordPayload_Deserialize,
  type CreateReportPayload_Deserialize,
  type CreateSnapshotPayload_Deserialize,
  type ListObservationsQuery,
  type ListPublishRecordsQuery_Deserialize,
  type ListReportsQuery_Deserialize,
  type OpsSummaryDto,
  type OpsSummaryQuery_Deserialize,
  type PerformanceObservationDto,
  type PublishRecordDto,
  type PublishSnapshotDto,
  type ReportDetailDto,
  type UpdatePublishRecordPayload_Deserialize,
} from "../../ipc/bindings";
import { queryDetailKey, queryListKey } from "../../shared/hooks";

type BadgeVariant = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

interface Definition {
  label: string;
  variant: BadgeVariant;
}

/** 发布记录状态（枚举 publish_status：draft / published / archived）。 */
const PUBLISH_STATUS_META: Readonly<Record<string, Definition>> = {
  draft: { label: "草稿", variant: "info" },
  published: { label: "已发布", variant: "success" },
  archived: { label: "已归档", variant: "neutral" },
};

/** 观测来源类型（枚举 source_type）。 */
const SOURCE_TYPE_LABELS: Readonly<Record<string, string>> = {
  manual_entry: "人工录入",
  platform_import: "平台导入",
  file_import: "文件导入",
  external_source: "外部来源",
  ai_generated: "AI 生成",
  system_computed: "系统计算",
  system_event: "系统事件",
};

/** 采集快照状态（枚举 collection_status：pending / collected / failed）。 */
const COLLECTION_STATUS_META: Readonly<Record<string, Definition>> = {
  pending: { label: "待采集", variant: "warning" },
  collected: { label: "已采集", variant: "success" },
  failed: { label: "采集失败", variant: "danger" },
};

/** Query key 前缀（约定 `[模块, 资源, …]`，M0-F-07、docs/06 §4.4）。 */
export const ANALYTICS_KEYS = {
  summary: (params: { projectId: string | null }): QueryKey =>
    queryListKey("analytics", "summary", { projectId: params.projectId }),
  records: (params: { projectId: string | null }): QueryKey =>
    queryListKey("analytics", "records", { projectId: params.projectId }),
  reports: (params: { accountId: string | null }): QueryKey =>
    queryListKey("analytics", "reports", { accountId: params.accountId }),
  reportDetail: (reportId: string): QueryKey => queryDetailKey("analytics", "reports", reportId),
  observations: (snapshotId: string): QueryKey =>
    queryListKey("analytics", "observations", { snapshotId: snapshotId }),
};

/** 变更成功后失效的查询前缀（运营记录 / 快照 / 观测 / 报告）。 */
export const ANALYTICS_INVALIDATION_PREFIXES: readonly QueryKey[] = [["analytics"]];

// ---- 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2） ----

export function fetchSummary(query: OpsSummaryQuery_Deserialize) {
  return commands.analyticsSummaryGet(query);
}

export function fetchRecords(query: ListPublishRecordsQuery_Deserialize) {
  return commands.publishRecordList(query);
}

export function fetchRecord(recordId: string) {
  return commands.publishRecordGet({ record_id: recordId });
}

export function createRecord(payload: CreatePublishRecordPayload_Deserialize) {
  return commands.publishRecordCreate(payload);
}

export function updateRecord(payload: UpdatePublishRecordPayload_Deserialize) {
  return commands.publishRecordUpdate(payload);
}

export function createSnapshot(payload: CreateSnapshotPayload_Deserialize) {
  return commands.publishSnapshotCreate(payload);
}

export function fetchObservations(query: ListObservationsQuery) {
  return commands.performanceObservationList(query);
}

export function createObservation(payload: CreateObservationPayload_Deserialize) {
  return commands.performanceObservationCreate(payload);
}

export function fetchReports(query: ListReportsQuery_Deserialize) {
  return commands.analyticsReportList(query);
}

export function fetchReportDetail(reportId: string) {
  return commands.analyticsReportGet({ report_id: reportId });
}

/** 创建分析报告（命令已封装；前端新建表单入口待后续卡开放，见模块头缺口说明）。 */
export function createReport(payload: CreateReportPayload_Deserialize) {
  return commands.analyticsReportCreate(payload);
}

/** 项目下拉选项（复用冻结 project_list 命令）。 */
export function fetchProjectOptions() {
  return commands.projectList({ page: 1, page_size: 100 });
}

// ---- 展示层映射 ----

export function publishStatusDefinition(status: string): Definition {
  return PUBLISH_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function collectionStatusDefinition(status: string): Definition {
  return COLLECTION_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function sourceTypeLabel(sourceType: string): string {
  return SOURCE_TYPE_LABELS[sourceType] ?? sourceType;
}

/** 计数展示：缺失 / 非有限值返回 null，由展示层按 — 处理，不填 0。 */
export function formatCount(value: number | null | undefined): string | null {
  if (value == null || !Number.isFinite(value)) return null;
  return String(value);
}

export interface ChartBucket {
  label: string;
  value: number;
}

/** 按平台分组记录数；空记录返回空数组（图表走空态，不补 0 占位）。 */
export function groupRecordsByPlatform(records: PublishRecordDto[]): ChartBucket[] {
  const counts = new Map<string, number>();
  for (const record of records) {
    const key = record.platform_id || "—";
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return [...counts.entries()].map(([label, value]) => ({ label, value }));
}

/** 按发布状态分组记录数。 */
export function groupRecordsByStatus(records: PublishRecordDto[]): ChartBucket[] {
  const counts = new Map<string, number>();
  for (const record of records) {
    const key = record.publish_status || "—";
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return [...counts.entries()].map(([label, value]) => ({ label, value }));
}

export interface AccountBucket {
  accountId: string;
  label: string;
  count: number;
}

/** 按账号分组记录数；账号缺失归入“未归属账号”。 */
export function groupRecordsByAccount(records: PublishRecordDto[]): AccountBucket[] {
  const counts = new Map<string, number>();
  for (const record of records) {
    const key = record.creator_account_id || "未归属账号";
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return [...counts.entries()].map(([accountId, count]) => ({
    accountId,
    label: accountId,
    count,
  }));
}

/** 按发布日期（yyyy-MM-dd）分组记录数；published_at 缺失不计入，不伪造趋势点。 */
export function recordsByDay(records: PublishRecordDto[]): ChartBucket[] {
  const counts = new Map<string, number>();
  for (const record of records) {
    const raw = record.published_at;
    if (!raw) continue;
    const day = raw.slice(0, 10);
    if (!day) continue;
    counts.set(day, (counts.get(day) ?? 0) + 1);
  }
  return [...counts.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([label, value]) => ({ label, value }));
}

/** 记录中出现过的平台选项（本地筛选用）。 */
export function platformOptions(records: PublishRecordDto[]): { value: string; label: string }[] {
  const set = new Set(records.map((r) => r.platform_id).filter((v): v is string => !!v));
  return [...set].map((value) => ({ value, label: value }));
}

/** 记录中出现过的账号选项（本地筛选用）。 */
export function accountOptionsFromRecords(records: PublishRecordDto[]): { value: string; label: string }[] {
  const set = new Set(records.map((r) => r.creator_account_id).filter((v): v is string => !!v));
  return [...set].map((value) => ({ value, label: value }));
}

export type {
  AnalyticsReportDto,
  OpsSummaryDto,
  PerformanceObservationDto,
  PublishRecordDto,
  PublishSnapshotDto,
  ReportDetailDto,
};
