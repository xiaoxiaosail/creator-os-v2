import { Badge } from "../../shared/ui";
import {
  gradeDefinition,
  reportStatusDefinition,
  taskStatusDefinition,
  verificationDefinition,
} from "./research-data";

/** 研究任务状态徽标（颜色走展示层元数据，未注册码回退中性并保留原文案）。 */
export function TaskStatusBadge({ status }: { status: string }) {
  const definition = taskStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 证据核查状态徽标。 */
export function VerificationBadge({ status }: { status: string }) {
  const definition = verificationDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 证据分级徽标（A / B / C）。 */
export function GradeBadge({ grade }: { grade: string }) {
  const definition = gradeDefinition(grade);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 报告状态徽标。 */
export function ReportStatusBadge({ status }: { status: string }) {
  const definition = reportStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 通用标签徽标（资料类型 / 来源等自由文本）；未设置展示 —。 */
export function TagBadge({ label }: { label: string | null | undefined }) {
  const trimmed = label?.trim();
  if (!trimmed) return <span className="text-muted-foreground">—</span>;
  return <Badge variant="neutral">{trimmed}</Badge>;
}
