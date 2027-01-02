/**
 * 发布与数据阶段数据约定（W5-10、docs/03 §4.12/§4.13、docs/05 发布与数据采集、docs/04 V1.2.3、docs/17 §5.4）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、不访问 SQLite / 文件系统；
 * - DTO 只引用 bindings 生成物，不自造字段；状态 / 来源文案仅用于展示，业务口径以后端命令返回为准；
 * - 缺失值、未采集指标以「—」展示，不补 0、不伪造指标 / 趋势 / 汇总。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type AccountDto,
  type AnalyticsReportDto,
  type AnalyticsReportVersionDto,
  type OpsSummaryDto,
  type PerformanceObservationDto,
  type PlatformDto,
  type PublishRecordDto,
  type PublishSnapshotDto,
} from "../../ipc/bindings";
import { queryDetailKey, queryListKey, querySubResourceKey } from "../../shared/hooks";
import { formatTick, type ChartDatum } from "../../widgets/charts";
import { accountNameMap, platformNameMap } from "../projects/project-data";

/** 选项下拉分页大小（账号 / 平台字典单项目取首屏即可）。 */
const OPTION_PAGE_SIZE = 100;

export const PUBLISH_KEYS = {
  records: (projectId: string): QueryKey => queryListKey("publish", "records", { projectId }),
  record: (recordId: string): QueryKey => queryDetailKey("publish", "record", recordId),
  observations: (snapshotId: string): QueryKey =>
    querySubResourceKey("publish", "snapshot", snapshotId, "observations"),
  summary: (projectId: string): QueryKey => queryDetailKey("publish", "summary", projectId),
  accounts: queryListKey("publish", "accounts"),
  platforms: queryListKey("publish", "platforms"),
  reports: queryListKey("publish", "reports"),
  report: (reportId: string): QueryKey => queryDetailKey("publish", "report", reportId),
};

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

export function fetchRecords(projectId: string) {
  return commands.publishRecordList({ project_id: projectId });
}

export function fetchRecord(recordId: string) {
  return commands.publishRecordGet({ record_id: recordId });
}

export function fetchSummary(projectId: string) {
  return commands.analyticsSummaryGet({ project_id: projectId });
}

export function fetchReports() {
  return commands.analyticsReportList({ creator_account_id: null });
}

export function fetchReport(reportId: string) {
  return commands.analyticsReportGet({ report_id: reportId });
}

export function fetchAccounts() {
  return commands.accountList({ page: 1, page_size: OPTION_PAGE_SIZE, status: "active" });
}

export function fetchPlatforms() {
  return commands.platformList();
}

export function fetchObservations(snapshotId: string) {
  return commands.performanceObservationList({ snapshot_id: snapshotId });
}

export function createRecord(payload: Parameters<typeof commands.publishRecordCreate>[0]) {
  return commands.publishRecordCreate(payload);
}

export function updateRecord(payload: Parameters<typeof commands.publishRecordUpdate>[0]) {
  return commands.publishRecordUpdate(payload);
}

// ---------------------------------------------------------------------------
// 展示层映射（未登记枚举回退中性并保留原文案；缺失值不填 0）
// ---------------------------------------------------------------------------

/** 发布记录状态（docs/04 §5.9 `publish_status`：draft / published / archived）。 */
export const PUBLISH_STATUS_OPTIONS: { value: string; label: string }[] = [
  { value: "draft", label: "草稿（未发布）" },
  { value: "published", label: "已发布" },
  { value: "archived", label: "已归档 / 下架" },
];

const PUBLISH_STATUS_LABEL: Readonly<Record<string, string>> = {
  draft: "草稿（未发布）",
  published: "已发布",
  archived: "已归档 / 下架",
};

const COLLECTION_STATUS_LABEL: Readonly<Record<string, string>> = {
  pending: "待采集",
  collected: "已采集",
  failed: "采集失败",
};

const SOURCE_TYPE_LABEL: Readonly<Record<string, string>> = {
  manual_entry: "手工录入",
  platform_import: "平台导入",
  file_import: "文件导入",
  external_source: "外部资料",
  ai_generated: "AI 生成",
  system_computed: "系统计算",
  system_event: "系统事件",
};

function labelOf(map: Readonly<Record<string, string>>, code: string | null | undefined): string {
  const key = (code ?? "").trim();
  return map[key] ?? (key || "—");
}

export function publishStatusLabel(status: string | null | undefined): string {
  return labelOf(PUBLISH_STATUS_LABEL, status);
}

export function collectionStatusLabel(status: string | null | undefined): string {
  return labelOf(COLLECTION_STATUS_LABEL, status);
}

export function sourceTypeLabel(sourceType: string | null | undefined): string {
  return labelOf(SOURCE_TYPE_LABEL, sourceType);
}

/** 报告类型为自由文本（后端无冻结枚举）；未登记时回退原始文案，不伪造分类。 */
export function reportTypeLabel(type: string | null | undefined): string {
  const key = (type ?? "").trim();
  return key || "—";
}

/** 空值 / 空串统一回退「—」；不补 0。 */
export function displayText(value: string | null | undefined): string {
  const text = (value ?? "").trim();
  return text || "—";
}

/** 指标名：指标字典列表命令未冻结，DTO 仅回传 `metric_id`，暂以原始 ID 展示（挂账 W0）。 */
export function metricLabel(metricId: string | null | undefined): string {
  return displayText(metricId);
}

/** 观测数值：规范化数值优先；非数值型回退平台原始文本；两者均缺展示「—」。 */
export function observationValue(obs: PerformanceObservationDto): string {
  if (obs.metric_value != null && Number.isFinite(obs.metric_value)) {
    return formatTick(obs.metric_value);
  }
  const text = (obs.metric_value_text ?? "").trim();
  return text || "—";
}

/** 趋势图数据点：label 取采集时间日期，value 取规范化数值；文本型观测值为 null（缺失不按 0 连线）。 */
export function buildTrendData(observations: PerformanceObservationDto[]): ChartDatum[] {
  return observations.map((obs) => ({
    label: obs.created_at ? obs.created_at.slice(0, 10) : "—",
    value:
      obs.metric_value != null && Number.isFinite(obs.metric_value) ? obs.metric_value : null,
  }));
}

/** 账号 id → 名称；未解析到回退「—」，不渲染原始 id。 */
export function accountNameFor(accounts: AccountDto[], accountId: string | null | undefined): string {
  return accountNameMap(accounts).get(accountId ?? "") ?? "—";
}

/** 平台 id → 名称；未解析到回退「—」，不渲染原始 id。 */
export function platformNameFor(platforms: PlatformDto[], platformId: string | null | undefined): string {
  return platformNameMap(platforms).get(platformId ?? "") ?? "—";
}

export type {
  AccountDto,
  AnalyticsReportDto,
  AnalyticsReportVersionDto,
  OpsSummaryDto,
  PerformanceObservationDto,
  PlatformDto,
  PublishRecordDto,
  PublishSnapshotDto,
};
