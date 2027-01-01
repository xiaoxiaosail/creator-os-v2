import { Badge } from "../../shared/ui";
import { priorityDefinition, topicStatusDefinition } from "./topic-data";

/** 选题状态徽标（颜色走展示层元数据，未注册码回退中性并保留原文案）。 */
export function TopicStatusBadge({ status }: { status: string }) {
  const definition = topicStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 优先级徽标；未设置展示 —。 */
export function PriorityBadge({ priority }: { priority: string | null | undefined }) {
  const definition = priorityDefinition(priority);
  if (!definition) return <span className="text-muted-foreground">—</span>;
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 通用标签徽标（内容类型 / 来源等自由文本）；未设置展示 —。 */
export function TagBadge({ label }: { label: string | null | undefined }) {
  if (!label || !label.trim()) return <span className="text-muted-foreground">—</span>;
  return <Badge variant="neutral">{label.trim()}</Badge>;
}
