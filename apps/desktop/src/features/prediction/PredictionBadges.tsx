import { Badge } from "../../shared/ui";
import {
  modelVersionStatusDefinition,
  predictionStatusDefinition,
  scenarioDefinition,
  targetTypeLabel,
} from "./prediction-data";

/** 预测运行状态徽标（颜色走展示层元数据，未注册码回退中性并保留原文案）。 */
export function PredictionStatusBadge({ status }: { status: string }) {
  const definition = predictionStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 预测情景徽标（基准 / 乐观 / 保守）。 */
export function ScenarioBadge({ scenario }: { scenario: string }) {
  const definition = scenarioDefinition(scenario);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 模型版本状态徽标。 */
export function ModelVersionStatusBadge({ status }: { status: string }) {
  const definition = modelVersionStatusDefinition(status);
  return <Badge variant={definition.variant}>{definition.label}</Badge>;
}

/** 预测对象类型标签。 */
export function TargetTypeBadge({ type }: { type: string }) {
  return <Badge variant="neutral">{targetTypeLabel(type)}</Badge>;
}

/** 自由文本标签；未设置展示 —。 */
export function TagBadge({ label }: { label: string | null | undefined }) {
  const trimmed = label?.trim();
  if (!trimmed) return <span className="text-muted-foreground">—</span>;
  return <Badge variant="neutral">{trimmed}</Badge>;
}
