/**
 * 制作阶段数据约定（W5-09、docs/03 §4.11、docs/05 §7、docs/02 CREA-005、docs/19 §3.2.2）。
 *
 * 本模块只做命令封装、Query key 与展示层映射：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、不访问 SQLite / 文件系统；
 * - DTO 只引用 bindings 生成物，不自造字段；状态 / 来源文案仅用于展示，业务口径以后端命令返回为准。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type ProductionRecordDto,
  type ProductionVersionDto,
} from "../../ipc/bindings";
import { queryDetailKey, queryListKey, querySubResourceKey } from "../../shared/hooks";

/** 列表分页大小（制作记录单项目，取首屏即可）。 */
const LIST_PAGE_SIZE = 50;

export const PRODUCTION_KEYS = {
  records: (projectId: string): QueryKey => queryListKey("production", "records", { projectId }),
  record: (recordId: string): QueryKey => queryDetailKey("production", "record", recordId),
  versions: (recordId: string): QueryKey =>
    querySubResourceKey("production", "record", recordId, "versions"),
};

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

export function fetchRecords(projectId: string) {
  return commands.productionRecordList({ project_id: projectId, page: 1, page_size: LIST_PAGE_SIZE });
}

export function fetchRecord(recordId: string) {
  return commands.productionRecordGet(recordId);
}

export function createRecord(payload: Parameters<typeof commands.productionRecordCreate>[0]) {
  return commands.productionRecordCreate(payload);
}

export function updateRecord(payload: Parameters<typeof commands.productionRecordUpdate>[0]) {
  return commands.productionRecordUpdate(payload);
}

export function createVersion(payload: Parameters<typeof commands.productionVersionCreate>[0]) {
  return commands.productionVersionCreate(payload);
}

// ---------------------------------------------------------------------------
// 展示层映射（未登记枚举回退中性并保留原文案）
// ---------------------------------------------------------------------------

/** 制作记录类型（迁移 `production_records.production_type`：shooting / editing）。 */
export const PRODUCTION_TYPE_OPTIONS: { value: string; label: string }[] = [
  { value: "shooting", label: "拍摄记录" },
  { value: "editing", label: "剪辑记录" },
];

/** 制作记录状态（状态机 planned → in_progress → completed；needs_retake 待补拍）。 */
export const PRODUCTION_STATUS_OPTIONS: { value: string; label: string }[] = [
  { value: "planned", label: "已计划" },
  { value: "in_progress", label: "进行中" },
  { value: "completed", label: "已完成" },
  { value: "needs_retake", label: "待补拍" },
];

/** 制作版本类型（迁移 `production_versions.version_type`：edit / final）。 */
export const VERSION_TYPE_OPTIONS: { value: string; label: string }[] = [
  { value: "edit", label: "剪辑版本" },
  { value: "final", label: "成片文件" },
];

/** 币种选项（成本存在时必填；未登记币种保留后端原文）。 */
export const CURRENCY_OPTIONS: { value: string; label: string }[] = [
  { value: "CNY", label: "CNY · ¥" },
  { value: "USD", label: "USD · $" },
];

function labelOf(map: Readonly<Record<string, string>>, code: string | null | undefined): string {
  const key = (code ?? "").trim();
  return map[key] ?? (key || "—");
}

const PRODUCTION_TYPE_LABEL: Readonly<Record<string, string>> = {
  shooting: "拍摄记录",
  editing: "剪辑记录",
};

const PRODUCTION_STATUS_LABEL: Readonly<Record<string, string>> = {
  planned: "已计划",
  in_progress: "进行中",
  completed: "已完成",
  needs_retake: "待补拍",
};

const VERSION_TYPE_LABEL: Readonly<Record<string, string>> = {
  edit: "剪辑版本",
  final: "成片文件",
};

const CURRENCY_SYMBOL: Readonly<Record<string, string>> = {
  CNY: "¥",
  USD: "$",
};

export function productionTypeLabel(type: string | null | undefined): string {
  return labelOf(PRODUCTION_TYPE_LABEL, type);
}

export function productionStatusLabel(status: string | null | undefined): string {
  return labelOf(PRODUCTION_STATUS_LABEL, status);
}

export function versionTypeLabel(type: string | null | undefined): string {
  return labelOf(VERSION_TYPE_LABEL, type);
}

/** 币种符号；未登记币种回退代码本身。 */
export function currencySymbol(code: string | null | undefined): string {
  const key = (code ?? "").trim();
  return CURRENCY_SYMBOL[key] ?? (key || "¥");
}

/**
 * 金额录入换算：编辑区按“元”输入，落库换算为最小货币单位（分）整数。
 * 空串返回 null（不写 0）；非有限数或负数返回 null，由表单层校验提示。
 */
export function parseCostMinor(amountText: string): number | null {
  const trimmed = amountText.trim();
  if (!trimmed) return null;
  const amount = Number(trimmed);
  if (!Number.isFinite(amount) || amount < 0) return null;
  return Math.round(amount * 100);
}

/** 元 → 展示文案（成本缺失返回 —；不补 0）。 */
export function costText(costMinor: number | null | undefined, currencyCode: string | null | undefined): string {
  if (costMinor == null) return "—";
  return `${currencySymbol(currencyCode)}${(costMinor / 100).toFixed(2)}`;
}

export type { ProductionRecordDto, ProductionVersionDto };
