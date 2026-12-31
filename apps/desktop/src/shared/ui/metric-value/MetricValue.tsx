import { ArrowDown, ArrowUp, Minus } from "lucide-react";
import { cn } from "../../lib/cn";
import { isNullValue, NULL_DISPLAY } from "../internal/null";

export type MetricDirection = "up" | "down" | "neutral";

export interface MetricValueProps {
  value: number | null | undefined;
  unit?: string;
  /** 小数精度；默认按原值展示。 */
  precision?: number;
  direction?: MetricDirection;
  prefix?: string;
  className?: string;
}

const directionMeta: Record<MetricDirection, { icon: typeof Minus; classes: string }> = {
  up: { icon: ArrowUp, classes: "text-success" },
  down: { icon: ArrowDown, classes: "text-danger" },
  neutral: { icon: Minus, classes: "text-muted-foreground" },
};

/** 指标数值（docs/20 §3.1 MetricValue）：null 显示 —，不显示 0。 */
export function MetricValue({ value, unit, precision, direction = "neutral", prefix, className }: MetricValueProps) {
  if (isNullValue(value)) {
    return <span className={cn("text-muted-foreground", className)}>{NULL_DISPLAY}</span>;
  }
  const formatted = precision === undefined ? String(value) : value.toFixed(precision);
  const DirectionIcon = directionMeta[direction].icon;
  return (
    <span className={cn("inline-flex items-center gap-1 font-medium text-foreground", className)}>
      <DirectionIcon className={cn("h-3.5 w-3.5", directionMeta[direction].classes)} aria-hidden="true" />
      {prefix}
      {formatted}
      {unit ? <span className="text-xs text-muted-foreground">{unit}</span> : null}
    </span>
  );
}
