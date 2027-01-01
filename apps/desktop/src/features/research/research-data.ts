/**
 * 研究中心数据约定（W5-04、docs/02 §8 RES-001~004、docs/03 §4.6、docs/17 §5.3、docs/19 §5.1）。
 *
 * 本模块只做命令封装、展示层映射与表单校验：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、
 *   不访问 SQLite / 文件系统 / 密钥；DTO 只引用 bindings 生成物，不自造字段；
 * - 状态 / 分级文案仅用于展示，业务口径以后端命令返回为准；
 * - 校验规则与后端 research_service 长度 / 必填口径对齐，前端校验用于即时反馈，
 *   最终合法性以后端 AppError 信封为准。
 *
 * 已知后端契约缺口（详见 feedback/W5-04.md 偏离申报）：
 * - 研究主张（research_claims）与主张-证据关联未暴露 IPC 命令，前端不展示主张结论；
 * - 报告历史版本列表 / 切换 / 恢复为新版本未暴露命令，前端只展示当前版本号与正文。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type ProjectDto,
  type ResearchEvidenceDto,
  type ResearchReportDto,
  type ResearchSourceDto,
  type ResearchTaskDto,
  type SortOrder,
} from "../../ipc/bindings";
import { queryListKey } from "../../shared/hooks";

/** 分页大小（与列表页 Pagination 对齐；大列表翻页加载，避免一次性拉取）。 */
export const LIST_PAGE_SIZE = 20;
/** 下拉选项一次拉取上限。 */
const OPTION_PAGE_SIZE = 100;

/** 名称类字段最大长度（对齐后端 NAME_MAX=100）。 */
export const NAME_MAX = 100;
/** 可选文本字段最大长度（对齐后端 TEXT_MAX=500）；报告正文上限另计。 */
export const TEXT_MAX = 500;
/** 报告正文最大长度（对齐后端 CONTENT_MAX=200_000，前端仅做软提醒）。 */
export const REPORT_CONTENT_MAX = 200_000;

type BadgeVariant = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

// ---------------------------------------------------------------------------
// 筛选条件与 Query key
// ---------------------------------------------------------------------------

/** 研究任务筛选（docs/17 §5.3 `research_task_list`）。 */
export interface TaskFilters {
  projectId: string | null;
  status: string | null;
  sortBy: "created_at" | "updated_at";
  sortOrder: SortOrder;
}

export const EMPTY_TASK_FILTERS: TaskFilters = {
  projectId: null,
  status: null,
  sortBy: "updated_at",
  sortOrder: "desc",
};

/** 研究资料筛选（`research_source_list` 仅支持按任务过滤）。 */
export interface SourceFilters {
  taskId: string | null;
}

export const EMPTY_SOURCE_FILTERS: SourceFilters = { taskId: null };

/** 研究证据筛选（`research_evidence_list` 支持按来源 / 分级过滤）。 */
export interface EvidenceFilters {
  sourceId: string | null;
  grade: string | null;
}

export const EMPTY_EVIDENCE_FILTERS: EvidenceFilters = { sourceId: null, grade: null };

/** 研究报告筛选（`research_report_list` 仅支持按任务过滤）。 */
export interface ReportFilters {
  taskId: string | null;
}

export const EMPTY_REPORT_FILTERS: ReportFilters = { taskId: null };

/** Query key 前缀（约定 `[模块, 资源, …]`，docs/06 §4.4、M0-F-07）。 */
export const RESEARCH_KEYS: {
  tasks: (filters: TaskFilters) => QueryKey;
  sources: (filters: SourceFilters) => QueryKey;
  evidence: (filters: EvidenceFilters) => QueryKey;
  reports: (filters: ReportFilters) => QueryKey;
  taskDetail: (id: string) => QueryKey;
  sourceDetail: (id: string) => QueryKey;
  reportDetail: (id: string) => QueryKey;
  projectOptions: QueryKey;
} = {
  tasks: (filters) =>
    queryListKey("research", "tasks", {
      projectId: filters.projectId,
      status: filters.status,
      sortBy: filters.sortBy,
      sortOrder: filters.sortOrder,
    }),
  sources: (filters) => queryListKey("research", "sources", { taskId: filters.taskId }),
  evidence: (filters) =>
    queryListKey("research", "evidence", { sourceId: filters.sourceId, grade: filters.grade }),
  reports: (filters) => queryListKey("research", "reports", { taskId: filters.taskId }),
  taskDetail: (id) => ["research", "task-detail", id],
  sourceDetail: (id) => ["research", "source-detail", id],
  reportDetail: (id) => ["research", "report-detail", id],
  projectOptions: queryListKey("research", "project-options"),
};

/** 变更成功后失效的查询前缀（列表 / 详情 / 概览统计）。 */
export const INVALIDATION_PREFIXES: ReadonlyArray<QueryKey> = [
  ["research"],
  ["dashboard"],
];

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

export function fetchTasks(filters: TaskFilters, page: number) {
  return commands.researchTaskList({
    page,
    page_size: LIST_PAGE_SIZE,
    project_id: filters.projectId,
    task_status: filters.status,
    sort_by: filters.sortBy,
    sort_order: filters.sortOrder,
  });
}

export function fetchTask(id: string) {
  return commands.researchTaskGet(id);
}

export function fetchSources(filters: SourceFilters, page: number) {
  return commands.researchSourceList({
    page,
    page_size: LIST_PAGE_SIZE,
    research_task_id: filters.taskId,
  });
}

export function fetchSource(id: string) {
  return commands.researchSourceGet(id);
}

export function fetchEvidence(filters: EvidenceFilters, page: number) {
  return commands.researchEvidenceList({
    page,
    page_size: LIST_PAGE_SIZE,
    research_source_id: filters.sourceId,
    evidence_grade: filters.grade,
  });
}

export function fetchReports(filters: ReportFilters, page: number) {
  return commands.researchReportList({
    page,
    page_size: LIST_PAGE_SIZE,
    research_task_id: filters.taskId,
  });
}

export function fetchReport(id: string) {
  return commands.researchReportGet(id);
}

/** 项目下拉选项（新建研究任务必填关联项目）。 */
export function fetchProjectOptions() {
  return commands.projectList({ page: 1, page_size: OPTION_PAGE_SIZE });
}

// ---------------------------------------------------------------------------
// 展示层状态 / 分级元数据（对齐迁移枚举；未注册码回退中性并保留原文案）
// ---------------------------------------------------------------------------

/** 研究任务状态（迁移 `research_task.task_status`，docs/02 §8.1、docs/04 §6.1）。 */
const TASK_STATUS_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  pending_research: { label: "待研究", variant: "neutral" },
  researching: { label: "研究中", variant: "primary" },
  pending_check: { label: "待核查", variant: "warning" },
  pending_review: { label: "待审核", variant: "warning" },
  completed: { label: "已完成", variant: "success" },
  paused: { label: "已暂停", variant: "neutral" },
  abandoned: { label: "已废弃", variant: "danger" },
};

/** 证据核查状态（迁移 `research_evidence.verification_status`，docs/04 §6.3）。 */
const VERIFICATION_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  pending_check: { label: "待核查", variant: "warning" },
  checked: { label: "已核查", variant: "success" },
  disputed: { label: "存在争议", variant: "warning" },
  rejected: { label: "已否定", variant: "danger" },
  outdated: { label: "已过期", variant: "neutral" },
};

/** 证据分级（docs/02 §8.3：A 学术 / B 行业 / C 实践案例）。 */
const GRADE_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  A: { label: "A 级 · 学术研究证据", variant: "success" },
  B: { label: "B 级 · 行业研究证据", variant: "info" },
  C: { label: "C 级 · 实践案例", variant: "neutral" },
};

/** 报告状态（迁移 `research_report.report_status`，docs/04 §6.4）。 */
const REPORT_STATUS_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  draft: { label: "草稿", variant: "info" },
  in_review: { label: "待审核", variant: "warning" },
  approved: { label: "已通过", variant: "success" },
};

export function taskStatusDefinition(status: string): { label: string; variant: BadgeVariant } {
  return TASK_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function verificationDefinition(status: string): { label: string; variant: BadgeVariant } {
  return VERIFICATION_META[status] ?? { label: status, variant: "neutral" };
}

export function gradeDefinition(grade: string): { label: string; variant: BadgeVariant } {
  return GRADE_META[grade] ?? { label: grade, variant: "neutral" };
}

export function reportStatusDefinition(status: string): { label: string; variant: BadgeVariant } {
  return REPORT_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

/** 任务终态：终态不可再编辑（对齐后端 INVALID_STATE 口径）。 */
export const TERMINAL_TASK_STATUSES: ReadonlyArray<string> = ["completed", "abandoned"];

export function isTerminalTask(status: string): boolean {
  return TERMINAL_TASK_STATUSES.includes(status);
}

/** 任务状态筛选选项（未登记状态不进选项）。 */
export const TASK_STATUS_OPTIONS: ReadonlyArray<{ value: string; label: string }> = Object.entries(
  TASK_STATUS_META,
).map(([value, meta]) => ({ value, label: meta.label }));

/** 证据分级筛选选项。 */
export const GRADE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = Object.entries(
  GRADE_META,
).map(([value, meta]) => ({ value, label: meta.label }));

/** 核查状态选项（证据表单可选初值）。 */
export const VERIFICATION_OPTIONS: ReadonlyArray<{ value: string; label: string }> = Object.entries(
  VERIFICATION_META,
).map(([value, meta]) => ({ value, label: meta.label }));

/** 资料类型为自由文本（docs/15 §3.1）；前端不做枚举校验。 */
export const SOURCE_TYPE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
  { value: "academic", label: "学术论文 / 研究报告" },
  { value: "industry", label: "行业资料 / 媒体报道" },
  { value: "case", label: "实践案例 / 经验帖" },
  { value: "other", label: "其他" },
];

// ---------------------------------------------------------------------------
// 名称映射（列表跨表关联：项目名 / 任务标题 / 资料标题）
// ---------------------------------------------------------------------------

/** 项目 id → 名称映射；未解析回退空值，不渲染原始 id。 */
export function projectNameMap(projects: ProjectDto[]): ReadonlyMap<string, string> {
  return new Map(projects.map((project) => [project.id, project.project_name]));
}

/** 任务 id → 标题映射。 */
export function taskTitleMap(tasks: ResearchTaskDto[]): ReadonlyMap<string, string> {
  return new Map(tasks.map((task) => [task.id, task.title]));
}

/** 资料 id → 标题映射。 */
export function sourceTitleMap(sources: ResearchSourceDto[]): ReadonlyMap<string, string> {
  return new Map(sources.map((source) => [source.id, source.title]));
}

/** 空文本回退展示（可选字段为 null / 空串时展示 —）。 */
export function fallbackText(value: string | null | undefined): string {
  const trimmed = value?.trim();
  return trimmed ? trimmed : "—";
}

function charCount(value: string): number {
  return [...value.trim()].length;
}

function isBlank(value: string): boolean {
  return value.trim().length === 0;
}

/** 可选文本长度校验（对齐后端 TEXT_MAX=500）。 */
export function optionalTextError(
  value: string,
  label: string,
  max = TEXT_MAX,
): string | undefined {
  if (!isBlank(value) && charCount(value) > max) return `${label}不能超过 ${max} 字`;
  return undefined;
}

export type {
  ResearchTaskDto,
  ResearchSourceDto,
  ResearchEvidenceDto,
  ResearchReportDto,
  ProjectDto,
};
