/**
 * 评分中心 / 项目评分阶段数据约定（W7-01、docs/03 §4.9/§5.6、docs/13、docs/17 §5.4、docs/20 §3.1）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：查询经统一 IPC 封装（useIpcQuery），
 * 不在前端直连 invoke / 数据库 / 文件系统；DTO 只引用 bindings 生成物，不自造字段。
 * 状态 / 方式 / 置信度文案仅用于展示，业务口径以后端命令返回为准。
 *
 * 已知后端契约缺口（详见 feedback/W7-01.md 偏离申报）：
 * - 评分明细 DTO 仅携带 dimension_id（维度 UUID），未暴露 dimension_code / dimension_name；
 *   模型版本维度配置也未暴露按版本读取的命令；前端不据 ID 推断编码或名称。
 * - 证据关联 DTO 仅携带 evidence_id 与 relevance_note，未暴露证据标题 / 摘要。
 * - 评分运行 DTO 仅携带 model_version_id，未回连模型名称；不展示未暴露的模型名。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type CompareRunsDto,
  type CompareRunsPayload,
  type CreateScoringRunPayload_Deserialize,
  type ExecuteScoringRunPayload_Deserialize,
  type ListScoringRunsQuery_Deserialize,
  type ScoringModelDto,
  type ScoringRunDetailDto,
  type ScoringRunDto,
} from "../../ipc/bindings";
import { queryDetailKey, queryListKey } from "../../shared/hooks";

type BadgeVariant = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

interface Definition {
  label: string;
  variant: BadgeVariant;
}

/** 评分运行状态（docs/13 §4.3；DB 校验 pending/running/completed/partial/failed/cancelled）。 */
const EVALUATION_STATUS_META: Readonly<Record<string, Definition>> = {
  pending: { label: "待执行", variant: "neutral" },
  running: { label: "执行中", variant: "primary" },
  completed: { label: "已完成", variant: "success" },
  partial: { label: "部分完成", variant: "warning" },
  failed: { label: "失败", variant: "danger" },
  cancelled: { label: "已取消", variant: "neutral" },
};

/** 评分方式（docs/13 §4.1；DB 校验 rubric_manual/ai_assisted/hybrid/deterministic）。 */
const SCORING_METHOD_META: Readonly<Record<string, Definition>> = {
  rubric_manual: { label: "人工评分", variant: "neutral" },
  ai_assisted: { label: "AI 辅助", variant: "info" },
  hybrid: { label: "混合评分", variant: "warning" },
  deterministic: { label: "规则计算", variant: "neutral" },
};

/** 置信程度（docs/13 §5.1；high/medium/low）。 */
const CONFIDENCE_META: Readonly<Record<string, Definition>> = {
  high: { label: "高可信", variant: "success" },
  medium: { label: "中可信", variant: "warning" },
  low: { label: "低可信", variant: "danger" },
};

/** 模型类别（docs/13 §2.3）。 */
const MODEL_CATEGORY_META: Readonly<Record<string, string>> = {
  topic: "选题评分",
  script: "文案评分",
  storyboard: "分镜评分",
  video: "成片评分",
  marketing: "营销传播",
  composite: "组合模型",
};

/** 模型版本状态（docs/13 §6.1）。 */
const MODEL_STATUS_META: Readonly<Record<string, Definition>> = {
  draft: { label: "草稿", variant: "info" },
  enabled: { label: "已启用", variant: "success" },
  disabled: { label: "已停用", variant: "neutral" },
  archived: { label: "已归档", variant: "neutral" },
};

/** 评分对象类型（docs/13 §2.2；不含组合模型）。 */
const TARGET_TYPE_LABELS: Readonly<Record<string, string>> = {
  topic: "选题",
  script: "文案",
  storyboard: "分镜",
  video: "成片",
  marketing: "营销传播",
};

/** Query key 前缀（约定 `[模块, 资源, …]`，M0-F-07、docs/06 §4.4）。 */
export const SCORING_KEYS = {
  models: (): QueryKey => queryListKey("scoring", "models"),
  runs: (params: { projectId: string; targetType: string | null; targetId: string | null }): QueryKey =>
    queryListKey("scoring", "runs", {
      projectId: params.projectId,
      targetType: params.targetType,
      targetId: params.targetId,
    }),
  runDetail: (runId: string): QueryKey => queryDetailKey("scoring", "runs", runId),
  compare: (leftRunId: string, rightRunId: string): QueryKey =>
    queryListKey("scoring", "compare", { left: leftRunId, right: rightRunId }),
};

/** 变更成功后失效的查询前缀（评分模型 / 运行列表与详情）。 */
export const SCORING_INVALIDATION_PREFIXES: readonly QueryKey[] = [["scoring"]];

/** 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。 */
export function fetchModels() {
  return commands.scoringModelList();
}

export function fetchRuns(query: ListScoringRunsQuery_Deserialize) {
  return commands.scoringRunList(query);
}

export function fetchRunDetail(runId: string) {
  return commands.scoringRunGet({ run_id: runId });
}

export function compareRuns(payload: CompareRunsPayload) {
  return commands.scoringRunCompare(payload);
}

export function createScoringRun(payload: CreateScoringRunPayload_Deserialize) {
  return commands.scoringRunCreate(payload);
}

export function executeScoringRun(payload: ExecuteScoringRunPayload_Deserialize) {
  return commands.scoringRunExecute(payload);
}

/** 项目下拉选项（评分记录按项目归属；复用冻结 project_list 命令）。 */
export function fetchProjectOptions() {
  return commands.projectList({ page: 1, page_size: 100 });
}

export function evaluationStatusDefinition(status: string): Definition {
  return EVALUATION_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function scoringMethodDefinition(method: string): Definition {
  return SCORING_METHOD_META[method] ?? { label: method, variant: "neutral" };
}

export function confidenceDefinition(level: string | null | undefined): Definition {
  if (!level) return { label: "—", variant: "neutral" };
  return CONFIDENCE_META[level] ?? { label: level, variant: "neutral" };
}

export function modelCategoryLabel(category: string): string {
  return MODEL_CATEGORY_META[category] ?? category;
}

export function modelStatusDefinition(status: string): Definition {
  return MODEL_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function targetTypeLabel(targetType: string): string {
  return TARGET_TYPE_LABELS[targetType] ?? targetType;
}

/** 对象类型筛选选项（与冻结命令 target_type 取值对齐）。 */
export const TARGET_TYPE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = Object.entries(
  TARGET_TYPE_LABELS,
).map(([value, label]) => ({ value, label }));

/**
 * 证据覆盖度展示：0–1 转百分比；缺失显示 `null`，由展示层按 `—` 处理，不填 0。
 */
export function formatCoverage(coverage: number | null | undefined): string | null {
  if (coverage == null || !Number.isFinite(coverage)) return null;
  return `${Math.round(coverage * 100)}%`;
}

export type {
  CompareRunsDto,
  ScoringModelDto,
  ScoringRunDetailDto,
  ScoringRunDto,
};
