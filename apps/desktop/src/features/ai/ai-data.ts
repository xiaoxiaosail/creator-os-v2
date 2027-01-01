/**
 * AI 工作台数据约定（W4-09、docs/18 §4.2 `/ai`、docs/19 §7.1、docs/03 §5.12、docs/09 §3–4/7）。
 *
 * 本模块只做命令封装、展示层映射与定位路由构造：
 * - 查询经统一 IPC 客户端（useIpcQuery），变更经 useIpcMutation，不直连 invoke、
 *   不访问 SQLite / 文件系统 / 密钥；DTO 只引用 bindings 生成物，不自造字段；
 * - 状态 / 文案仅用于展示，业务口径以后端命令返回为准；null 缺失值展示 —，不用 0 或假值填充；
 * - 生成物中未暴露的命令（客户端连接清单、工具/Skills/Resources 注册表、服务商目录、
 *   任务重试/取消命令）不在本模块补造，对应页面按数据不足显式呈现。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type AiTaskDto,
  type ApprovalDto,
  type AuditLogEntry,
} from "../../ipc/bindings";
import { queryListKey } from "../../shared/hooks";

/** 列表分页大小（与表格分页对齐；大列表翻页加载，避免一次性拉取）。 */
export const AI_PAGE_SIZE = 20;

// ---------------------------------------------------------------------------
// 筛选条件与 Query key
// ---------------------------------------------------------------------------

/** AI 任务筛选（`ai_task_list`；通道为前端展示层过滤）。 */
export interface AiTaskFilters {
  status: string | null;
  channel: string | null;
  projectId: string | null;
}

export const EMPTY_TASK_FILTERS: AiTaskFilters = { status: null, channel: null, projectId: null };

/** 审批分组（docs/09 §3.3：today / history / all，默认 today 由页面层决定）。 */
export type ApprovalScope = "today" | "history" | "all";

/** Query key 约定（docs/06 §4.4、M0-F-07）：`[ai, 资源, …]`。 */
export const AI_KEYS: {
  tasks: (filters: AiTaskFilters) => QueryKey;
  taskDetail: (id: string) => QueryKey;
  approvals: (scope: ApprovalScope, status: string | null) => QueryKey;
  approvalDetail: (id: string) => QueryKey;
  activityLog: (resourceType: string) => QueryKey;
  health: QueryKey;
} = {
  tasks: (filters) =>
    queryListKey("ai", "tasks", {
      status: filters.status,
      channel: filters.channel,
      projectId: filters.projectId,
    }),
  taskDetail: (id) => ["ai", "task-detail", id],
  approvals: (scope, status) => queryListKey("ai", "approvals", { scope, status }),
  approvalDetail: (id) => ["ai", "approval-detail", id],
  activityLog: (resourceType) => queryListKey("ai", "activity-log", { resourceType }),
  health: queryListKey("ai", "health"),
};

/** 变更成功 / 事件到达后失效的查询前缀（列表 / 详情 / 健康快照）。 */
export const AI_INVALIDATION_PREFIXES: ReadonlyArray<QueryKey> = [["ai"]];

// ---------------------------------------------------------------------------
// 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。
// ---------------------------------------------------------------------------

/** 分页查询 AI 任务（`ai_task_list`；状态 / 项目由服务端过滤，通道在前端展示层过滤；后端默认创建时间倒序）。 */
export function fetchTasks(filters: AiTaskFilters, page: number) {
  return commands.aiTaskList({
    page,
    page_size: AI_PAGE_SIZE,
    task_status: filters.status,
    task_type: null,
    related_project_id: filters.projectId,
  });
}

/** 按 ID 读取 AI 任务（`ai_task_get`）。 */
export function fetchTask(id: string) {
  return commands.aiTaskGet(id);
}

/** 列出审批记录（`ai_approval_list`；读取前服务层做到期销毁兜底检查，docs/09 §3.4）。 */
export function fetchApprovals(scope: ApprovalScope, status: string | null) {
  return commands.aiApprovalList({
    scope,
    status,
    operation_type: null,
    task_id: null,
    limit: 100,
  });
}

/** 按 ID 读取审批详情（`ai_approval_get`）。 */
export function fetchApproval(id: string) {
  return commands.aiApprovalGet(id);
}

/** 审批决策（`ai_approval_decide`：approve / reject / request_change，docs/09 §5.2）。 */
export function decideApproval(payload: {
  id: string;
  decision: "approve" | "reject" | "request_change";
  comment?: string | null;
}) {
  return commands.aiApprovalDecide({
    id: payload.id,
    decision: payload.decision,
    approver_id: null,
    comment: payload.comment ?? null,
  });
}

/** 取消审批（`ai_approval_cancel`：任务取消 / 发起者撤回 / 关联任务终态未执行，docs/09 §5.4）。 */
export function cancelApproval(id: string) {
  return commands.aiApprovalCancel(id);
}

/** AI 相关操作记录（`audit_log_list`；resource_type 见下方 ACTIVITY_LOG_RESOURCES）。 */
export function fetchActivityLogs(resourceType: string) {
  return commands.auditLogList({ page: 1, page_size: AI_PAGE_SIZE }, resourceType, null);
}

/** 健康快照（`app_health_get`；mcp / ai_provider 项，未实现检查返回 disabled + 原因）。 */
export function fetchAiHealth() {
  return commands.appHealthGet();
}

// ---------------------------------------------------------------------------
// 展示层状态元数据（对齐迁移枚举；未注册码回退中性并保留原文案）
// ---------------------------------------------------------------------------

type BadgeVariant = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

/** AI 任务状态（docs/05 §8.4 `ai_tasks.task_status`，docs/03 §7.3）。 */
const TASK_STATUS_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  pending_submit: { label: "待提交", variant: "neutral" },
  submitted: { label: "已提交", variant: "info" },
  running: { label: "执行中", variant: "primary" },
  waiting_input: { label: "等待输入", variant: "warning" },
  pending_review: { label: "待审核", variant: "warning" },
  accepted: { label: "已接受", variant: "success" },
  rejected: { label: "已拒绝", variant: "danger" },
  failed: { label: "执行失败", variant: "danger" },
  cancelled: { label: "已取消", variant: "neutral" },
};

/** 审批状态（docs/09 §4.1 `ai_approvals.approval_status`）。 */
const APPROVAL_STATUS_META: Readonly<Record<string, { label: string; variant: BadgeVariant }>> = {
  pending: { label: "待审批", variant: "warning" },
  approved: { label: "已通过", variant: "success" },
  rejected: { label: "已拒绝", variant: "danger" },
  expired: { label: "已失效", variant: "neutral" },
  cancelled: { label: "已取消", variant: "neutral" },
  destroyed: { label: "已销毁", variant: "neutral" },
};

/** 接入通道（docs/02 AI-006 双通道；DTO `connection_type`）。 */
const CONNECTION_META: Readonly<Record<string, string>> = {
  external_mcp: "外部 AI 客户端（MCP）",
  direct_api: "直接 API",
};

/** operation_type 编码（docs/09 §2.3）。 */
const OPERATION_TYPE_META: Readonly<Record<string, string>> = {
  script_overwrite: "覆盖现有文案",
  published_record_modify: "修改已发布内容的历史记录",
  storyboard_key_data_modify: "变更或覆盖已确认分镜关键数据",
  scoring_weight_modify: "修改评分模型权重",
  prediction_param_modify: "修改预测模型参数",
  important_material_delete: "删除重要资料",
  publish_execute: "执行发布相关操作",
  batch_write: "批量写入",
  irreversible_operation: "其他不可逆操作",
  project_create: "创建内容项目",
  topic_create: "创建选题",
  research_record_create: "新增资料记录",
  tag_add: "添加标签",
  draft_generate: "生成草稿",
  other: "其他",
};

export function taskStatusDefinition(status: string | null | undefined): {
  label: string;
  variant: BadgeVariant;
} {
  return TASK_STATUS_META[status ?? ""] ?? { label: status ?? "—", variant: "neutral" };
}

export function approvalStatusDefinition(status: string | null | undefined): {
  label: string;
  variant: BadgeVariant;
} {
  return APPROVAL_STATUS_META[status ?? ""] ?? { label: status ?? "—", variant: "neutral" };
}

export function connectionLabel(connectionType: string | null | undefined): string {
  return CONNECTION_META[connectionType ?? ""] ?? connectionType ?? "—";
}

export function operationTypeLabel(operationType: string | null | undefined): string {
  return OPERATION_TYPE_META[operationType ?? ""] ?? operationType ?? "—";
}

/** 任务状态筛选选项（未登记状态不进选项）。 */
export const TASK_STATUS_OPTIONS: { value: string; label: string }[] = Object.entries(
  TASK_STATUS_META,
).map(([value, meta]) => ({ value, label: meta.label }));

/** 通道筛选选项。 */
export const CONNECTION_OPTIONS: { value: string; label: string }[] = Object.entries(CONNECTION_META).map(
  ([value, label]) => ({ value, label }),
);

/** 审批状态筛选选项（未登记状态不进选项）。 */
export const APPROVAL_STATUS_OPTIONS: { value: string; label: string }[] = Object.entries(
  APPROVAL_STATUS_META,
).map(([value, meta]) => ({ value, label: meta.label }));

// ---------------------------------------------------------------------------
// 审批动作可用性（docs/09 §4.2 状态迁移、§5.2、§5.4）
// ---------------------------------------------------------------------------

/** 终态：不可再受理任何审批动作。 */
export const APPROVAL_TERMINAL_STATUSES: ReadonlySet<string> = new Set([
  "rejected",
  "expired",
  "cancelled",
  "destroyed",
]);

/** 审批是否可执行「通过并执行 / 拒绝 / 要求修改」：仅 pending。 */
export function canReviewApproval(status: string | null | undefined): boolean {
  return status === "pending";
}

/** 审批是否可取消：pending 或未执行的 approved（docs/09 §5.4）。 */
export function canCancelApproval(status: string | null | undefined): boolean {
  return status === "pending" || status === "approved";
}

/** 是否终态（不展示操作入口）。 */
export function isApprovalTerminal(status: string | null | undefined): boolean {
  return APPROVAL_TERMINAL_STATUSES.has(status ?? "");
}

/** 审批记录是否仍在列表可见：destroyed 仅审计可查（docs/09 §3.4、§5.4）。 */
export function isDestroyedApproval(status: string | null | undefined): boolean {
  return status === "destroyed";
}

// ---------------------------------------------------------------------------
// 映射与回退
// ---------------------------------------------------------------------------

/** 空文本回退展示（可选字段为 null / 空串时展示 —）。 */
export function fallbackText(value: string | null | undefined): string {
  const trimmed = value?.trim();
  return trimmed ? trimmed : "—";
}

/** AI 操作记录纳入的资源类型（审批记录 + MCP 工具调用；其他写入 / 审核记录随后端命令扩展）。 */
export const ACTIVITY_LOG_RESOURCES: ReadonlyArray<{ value: string; label: string }> = [
  { value: "ai_approval", label: "操作审批" },
  { value: "mcp_tool", label: "MCP 工具调用" },
];

/** 审批记录按今日 / 历史分组（docs/09 §3.3；分组归属以后端 approval_date 为准）。 */
export function approvalGroupLabel(scope: ApprovalScope): string {
  return scope === "today" ? "今日审批记录" : "历史审批记录";
}

export type { AiTaskDto, ApprovalDto, AuditLogEntry };
