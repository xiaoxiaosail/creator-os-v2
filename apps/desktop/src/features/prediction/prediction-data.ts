/**
 * 预测中心 / 项目预测阶段数据约定（W7-02、docs/03 §4.10/§5.7、docs/14、docs/17 §5.4、docs/20）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：查询经统一 IPC 封装（useIpcQuery），
 * 不在前端直连 invoke / 数据库 / 文件系统；DTO 只引用 bindings 生成物，不自造字段。
 * 状态 / 情景 / 版本状态文案仅用于展示，业务口径以后端命令返回为准。
 *
 * 已知后端契约缺口（详见 feedback/W7-02.md 偏离申报）：
 * - 预测结果 DTO 未暴露主要影响因素 / 风险提示字段（docs/14 §4.3），前端不编造因素与风险文案。
 * - 运行 DTO 仅携带 prediction_model_version_id，未回连模型名称 / 版本号；不展示未暴露的模型名。
 * - 误差命令按 run_id 查询，未暴露跨项目 / 跨模型的汇总误差与区间覆盖率命令；预测中心准确性
 *   聚合面板待后端命令开放后再展示。
 * - 未暴露模型校准记录 / 模型实验查询命令；校准状态只能从结果的 confidence_level / probability
 *   是否为空推断“未校准”，不展示校准明细。
 * - 目标版本选择上下文（选题 / 文案 / 分镜版本列表）未暴露命令，前端不提供“发起预测”表单；
 *   prediction_run_create / prediction_run_execute 命令已在数据层封装，待选择上下文开放后接入。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type ComparePredictionRunsDto,
  type ComparePredictionRunsPayload,
  type CreatePredictionRunPayload_Deserialize,
  type ExecutePredictionPayload_Deserialize,
  type FeatureSnapshotDto,
  type ListErrorsQuery,
  type ListPredictionRunsQuery_Deserialize,
  type PredictionErrorDto,
  type PredictionModelDetailDto,
  type PredictionResultDto,
  type PredictionRunDetailDto,
  type PredictionRunDto,
  type RecalculateErrorPayload_Deserialize,
} from "../../ipc/bindings";
import { queryDetailKey, queryListKey, querySubResourceKey } from "../../shared/hooks";

type BadgeVariant = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

interface Definition {
  label: string;
  variant: BadgeVariant;
}

/** 预测运行状态（docs/14 §2.2）。 */
const PREDICTION_STATUS_META: Readonly<Record<string, Definition>> = {
  pending: { label: "待执行", variant: "neutral" },
  feature_preparing: { label: "特征准备中", variant: "info" },
  running: { label: "执行中", variant: "primary" },
  completed: { label: "已完成", variant: "success" },
  insufficient_data: { label: "数据不足", variant: "warning" },
  failed: { label: "失败", variant: "danger" },
  cancelled: { label: "已取消", variant: "neutral" },
};

/** 预测情景类型（docs/14 §4.2：base / optimistic / pessimistic）。 */
const SCENARIO_META: Readonly<Record<string, Definition>> = {
  base: { label: "基准", variant: "neutral" },
  optimistic: { label: "乐观", variant: "success" },
  pessimistic: { label: "保守", variant: "warning" },
};

/** 模型版本状态（docs/14 §6.1：draft / enabled / disabled / archived）。 */
const MODEL_VERSION_STATUS_META: Readonly<Record<string, Definition>> = {
  draft: { label: "草稿", variant: "info" },
  enabled: { label: "已启用", variant: "success" },
  disabled: { label: "已停用", variant: "neutral" },
  archived: { label: "已归档", variant: "neutral" },
};

/** 预测对象类型（与评分对象类型取值对齐）。 */
const TARGET_TYPE_LABELS: Readonly<Record<string, string>> = {
  topic: "选题",
  script: "文案",
  storyboard: "分镜",
  video: "成片",
  marketing: "营销传播",
};

/** Query key 前缀（约定 `[模块, 资源, …]`，M0-F-07、docs/06 §4.4）。 */
export const PREDICTION_KEYS = {
  models: (): QueryKey => queryListKey("prediction", "models"),
  runs: (params: { projectId: string; targetType: string | null; targetId: string | null }): QueryKey =>
    queryListKey("prediction", "runs", {
      projectId: params.projectId,
      targetType: params.targetType,
      targetId: params.targetId,
    }),
  runDetail: (runId: string): QueryKey => queryDetailKey("prediction", "runs", runId),
  compare: (leftRunId: string, rightRunId: string): QueryKey =>
    queryListKey("prediction", "compare", { left: leftRunId, right: rightRunId }),
  errors: (runId: string): QueryKey => querySubResourceKey("prediction", "runs", runId, "errors"),
};

/** 变更成功后失效的查询前缀（预测模型 / 运行列表与详情）。 */
export const PREDICTION_INVALIDATION_PREFIXES: readonly QueryKey[] = [["prediction"]];

/** 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。 */
export function fetchModels() {
  return commands.predictionModelList();
}

export function fetchRuns(query: ListPredictionRunsQuery_Deserialize) {
  return commands.predictionRunList(query);
}

export function fetchRunDetail(runId: string) {
  return commands.predictionRunGet({ run_id: runId });
}

export function compareRuns(payload: ComparePredictionRunsPayload) {
  return commands.predictionRunCompare(payload);
}

export function fetchErrors(query: ListErrorsQuery) {
  return commands.predictionErrorList(query);
}

/** 项目下拉选项（预测记录按项目归属；复用冻结 project_list 命令）。 */
export function fetchProjectOptions() {
  return commands.projectList({ page: 1, page_size: 100 });
}

/** 发起预测运行（命令已封装；前端表单入口待目标版本选择上下文开放后接入，见模块头缺口说明）。 */
export function createPredictionRun(payload: CreatePredictionRunPayload_Deserialize) {
  return commands.predictionRunCreate(payload);
}

/** 执行预测运行（命令已封装；前端入口待同上开放后接入）。 */
export function executePredictionRun(payload: ExecutePredictionPayload_Deserialize) {
  return commands.predictionRunExecute(payload);
}

/** 重算预测误差（命令已封装；前端入口待误差对比面板开放后接入）。 */
export function recalculateError(payload: RecalculateErrorPayload_Deserialize) {
  return commands.predictionErrorRecalculate(payload);
}

export function predictionStatusDefinition(status: string): Definition {
  return PREDICTION_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function scenarioDefinition(scenario: string): Definition {
  return SCENARIO_META[scenario] ?? { label: scenario, variant: "neutral" };
}

export function modelVersionStatusDefinition(status: string): Definition {
  return MODEL_VERSION_STATUS_META[status] ?? { label: status, variant: "neutral" };
}

export function targetTypeLabel(targetType: string): string {
  return TARGET_TYPE_LABELS[targetType] ?? targetType;
}

/** 对象类型筛选选项（与冻结命令 target_type 取值对齐）。 */
export const TARGET_TYPE_OPTIONS: { value: string; label: string }[] = Object.entries(
  TARGET_TYPE_LABELS,
).map(([value, label]) => ({ value, label }));

/**
 * 数值展示：缺失 / 非有限值返回 `null`，由展示层按 `—` 处理，不填 0。
 */
export function formatNumber(value: number | null | undefined): string | null {
  if (value == null || !Number.isFinite(value)) return null;
  return String(value);
}

/**
 * 预测区间展示：上下界均缺失返回 null；任一侧缺失用 — 补齐。
 */
export function formatInterval(
  lower: number | null | undefined,
  upper: number | null | undefined,
): string | null {
  const hasLower = lower != null && Number.isFinite(lower);
  const hasUpper = upper != null && Number.isFinite(upper);
  if (!hasLower && !hasUpper) return null;
  return `[${hasLower ? lower : "—"} ~ ${hasUpper ? upper : "—"}]`;
}

/**
 * 置信水平 / 概率展示：无校准依据（NULL）返回 null，由展示层标注“未校准”，不伪造概率。
 * 0–1 数值按百分比展示；其余原值回退。
 */
export function formatConfidence(level: number | null | undefined): string | null {
  if (level == null || !Number.isFinite(level)) return null;
  if (level >= 0 && level <= 1) return `${Math.round(level * 100)}%`;
  return String(level);
}

/** 区间是否覆盖：true=是 / false=否 / null=无区间记录，由展示层按 — 处理。 */
export function intervalCoveredLabel(covered: boolean | null | undefined): string | null {
  if (covered == null) return null;
  return covered ? "是" : "否";
}

/** 特征快照摘要（JSON 字符串）；解析失败按原文保留，不编造来源汇总。 */
export function snapshotSummary(snapshot: FeatureSnapshotDto | null | undefined): string | null {
  const raw = snapshot?.source_summary_json;
  if (!raw) return null;
  return raw;
}

export type {
  ComparePredictionRunsDto,
  PredictionErrorDto,
  PredictionModelDetailDto,
  PredictionResultDto,
  PredictionRunDetailDto,
  PredictionRunDto,
};
