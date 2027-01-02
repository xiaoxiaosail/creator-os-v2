import { Badge } from "../../shared/ui";
import {
  confidenceDefinition,
  evaluationStatusDefinition,
  modelCategoryLabel,
  modelStatusDefinition,
  scoringMethodDefinition,
  targetTypeLabel,
} from "./scoring-data";

/** 评分运行状态徽标（颜色走展示层元数据，未注册码回退中性并保留原文案）。 */
export function EvaluationStatusBadge({ status }: { status: string }) {
  const definition = evaluationStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 评分方式徽标（AI 辅助 / 人工 / 混合 / 规则，docs/13 §5.4）。 */
export function MethodBadge({ method }: { method: string }) {
  const definition = scoringMethodDefinition(method);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 证据可信程度徽标；缺失显示 —。 */
export function ConfidenceBadge({ level }: { level: string | null | undefined }) {
  const definition = confidenceDefinition(level);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 模型类别标签。 */
export function CategoryBadge({ category }: { category: string }) {
  return <Badge variant="neutral">{modelCategoryLabel(category)}</Badge>;
}

/** 模型状态徽标。 */
export function ModelStatusBadge({ status }: { status: string }) {
  const definition = modelStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 评分对象类型标签。 */
export function TargetTypeBadge({ type }: { type: string }) {
  return <Badge variant="neutral">{targetTypeLabel(type)}</Badge>;
}

/** 自由文本标签；未设置展示 —。 */
export function TagBadge({ label }: { label: string | null | undefined }) {
  const trimmed = label?.trim();
  if (!trimmed) return <span className="text-muted-foreground">—</span>;
  return <Badge variant="neutral">{trimmed}</Badge>;
}
