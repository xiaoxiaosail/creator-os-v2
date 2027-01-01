import { Badge } from "../../shared/ui";
import {
  approvalStatusDefinition,
  connectionLabel,
  fallbackText,
  taskStatusDefinition,
} from "./ai-data";

/** AI 任务状态徽标（颜色走展示层元数据，未注册码回退中性并保留原文案）。 */
export function AiTaskStatusBadge({ status }: { status: string | null | undefined }) {
  const definition = taskStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 审批状态徽标（docs/09 §4.1）。 */
export function ApprovalStatusBadge({ status }: { status: string | null | undefined }) {
  const definition = approvalStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 接入通道徽标（docs/02 AI-006 双通道）。 */
export function ConnectionBadge({ connectionType }: { connectionType: string | null | undefined }) {
  return <Badge variant="neutral">{connectionLabel(connectionType)}</Badge>;
}

/** 目标对象摘要（类型 + ID；缺失展示 —）。 */
export function TargetObjectBadge({
  objectType,
  objectId,
}: {
  objectType: string | null | undefined;
  objectId: string | null | undefined;
}) {
  const type = fallbackText(objectType);
  if (objectId) {
    return (
      <span className="text-sm text-foreground">
        {type}
        <span className="text-muted-foreground"> / {objectId}</span>
      </span>
    );
  }
  return <span className="text-sm text-foreground">{type}</span>;
}
