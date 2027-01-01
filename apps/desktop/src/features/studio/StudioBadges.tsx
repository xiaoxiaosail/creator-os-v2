import { Badge } from "../../shared/ui";
import { statusDefinition } from "./studio-data";

/** 文案 / 分镜状态徽标（颜色走展示层元数据；未注册码回退中性并保留原文案）。 */
export function StudioStatusBadge({ status }: { status: string }) {
  const definition = statusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}
