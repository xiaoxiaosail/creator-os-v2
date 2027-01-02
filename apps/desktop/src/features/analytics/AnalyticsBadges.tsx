import { Badge } from "../../shared/ui";
import { publishStatusDefinition, sourceTypeLabel } from "./analytics-data";

/** 发布记录状态徽标（枚举 publish_status；未知码回退中性并保留原文案）。 */
export function PublishStatusBadge({ status }: { status: string }) {
  const definition = publishStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 观测来源类型徽标（枚举 source_type）。 */
export function SourceTypeBadge({ sourceType }: { sourceType: string }) {
  return <Badge variant="neutral">{sourceTypeLabel(sourceType)}</Badge>;
}
