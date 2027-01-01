import type { LucideIcon } from "lucide-react";
import { AlertCircle, AlertTriangle, CheckCircle2, CircleDot, Info, Zap } from "lucide-react";
import { Badge } from "../badge/Badge";

export type StatusTone = "neutral" | "primary" | "success" | "warning" | "danger" | "info";

export interface StatusDefinition {
  tone: StatusTone;
  label: string;
}

/**
 * 业务状态枚举注册表（docs/20 §3.1 StatusBadge）：项目 / 阶段 / 版本 / 发布 / 预测 / 评分 /
 * AI 任务 / 审批 / 审核 / 后台任务 / 导入 / 存储。新增状态必须先注册，禁止页面自造颜色。
 */
export const STATUS_REGISTRY: Record<string, StatusDefinition> = {
  // 项目状态
  project_active: { tone: "success", label: "进行中" },
  project_draft: { tone: "info", label: "草稿" },
  project_archived: { tone: "neutral", label: "已归档" },
  // 阶段状态
  stage_done: { tone: "success", label: "已完成" },
  stage_current: { tone: "primary", label: "进行中" },
  stage_upcoming: { tone: "neutral", label: "未开始" },
  stage_blocked: { tone: "warning", label: "受阻" },
  // 版本状态
  version_draft: { tone: "info", label: "草稿" },
  version_published: { tone: "success", label: "已发布" },
  version_history: { tone: "neutral", label: "历史版本" },
  // 发布状态
  release_pending: { tone: "warning", label: "待发布" },
  release_published: { tone: "success", label: "已发布" },
  release_failed: { tone: "danger", label: "发布失败" },
  // 预测状态
  prediction_pending: { tone: "warning", label: "预测中" },
  prediction_ready: { tone: "success", label: "已出预测" },
  prediction_insufficient: { tone: "info", label: "数据不足" },
  // 评分状态
  score_good: { tone: "success", label: "良好" },
  score_medium: { tone: "warning", label: "一般" },
  score_poor: { tone: "danger", label: "偏弱" },
  score_missing: { tone: "neutral", label: "未评分" },
  // AI 任务状态
  ai_pending: { tone: "neutral", label: "待提交" },
  ai_submitted: { tone: "info", label: "已提交" },
  ai_running: { tone: "primary", label: "执行中" },
  ai_waiting_input: { tone: "warning", label: "等待输入" },
  ai_reviewing: { tone: "warning", label: "待审核" },
  ai_accepted: { tone: "success", label: "已接受" },
  ai_rejected: { tone: "danger", label: "已拒绝" },
  ai_failed: { tone: "danger", label: "执行失败" },
  ai_cancelled: { tone: "neutral", label: "已取消" },
  // 审批状态
  approval_pending: { tone: "warning", label: "待审批" },
  approval_approved: { tone: "success", label: "已通过" },
  approval_rejected: { tone: "danger", label: "已拒绝" },
  approval_expired: { tone: "neutral", label: "已过期" },
  approval_cancelled: { tone: "neutral", label: "已取消" },
  // 审核状态
  review_pending: { tone: "warning", label: "待审核" },
  review_approved: { tone: "success", label: "审核通过" },
  review_rejected: { tone: "danger", label: "审核驳回" },
  // 后台任务状态
  task_queued: { tone: "neutral", label: "排队中" },
  task_running: { tone: "primary", label: "进行中" },
  task_done: { tone: "success", label: "已完成" },
  task_failed: { tone: "danger", label: "失败" },
  // 导入状态
  import_pending: { tone: "neutral", label: "等待处理" },
  import_processing: { tone: "primary", label: "导入中" },
  import_done: { tone: "success", label: "导入完成" },
  import_failed: { tone: "danger", label: "导入失败" },
  // 存储状态
  storage_online: { tone: "success", label: "在线" },
  storage_offline: { tone: "danger", label: "离线" },
  storage_syncing: { tone: "info", label: "同步中" },
};

const toneIcon: Record<StatusTone, LucideIcon> = {
  neutral: CircleDot,
  primary: Zap,
  success: CheckCircle2,
  warning: AlertTriangle,
  danger: AlertCircle,
  info: Info,
};

/** 取状态定义；未注册状态回退中性色并保留原始文案（不在此处自造颜色）。 */
export function getStatusDefinition(status: string): StatusDefinition {
  return STATUS_REGISTRY[status] ?? { tone: "neutral", label: status };
}

export interface StatusBadgeProps {
  /** 注册表状态码；未注册时按中性徽标展示传入文案。 */
  status: string;
  /** 覆盖注册表文案。 */
  label?: string;
  className?: string;
}

/** 统一状态徽标（颜色 + 图标 + 文案，不只靠颜色，docs/20 §3.1、docs/05 §11.6）。 */
export function StatusBadge({ status, label, className }: StatusBadgeProps) {
  const definition = getStatusDefinition(status);
  const Icon = toneIcon[definition.tone];
  return (
    <Badge variant={definition.tone} dot={false} className={className}>
      <Icon className="h-3 w-3" aria-hidden="true" />
      {label ?? definition.label}
    </Badge>
  );
}
