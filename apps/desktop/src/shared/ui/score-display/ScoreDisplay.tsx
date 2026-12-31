import { cn } from "../../lib/cn";
import { isNullValue, NULL_DISPLAY } from "../internal/null";

export interface ScoreDimension {
  label: string;
  value: number | null | undefined;
}

export interface ScoreDisplayProps {
  score: number | null | undefined;
  /** 满分，默认 100。 */
  max?: number;
  /** 分维度明细；缺失分显示 —，不画成 0。 */
  dimensions?: ScoreDimension[];
  className?: string;
}

function bandOf(ratio: number): { label: string; classes: string } {
  if (ratio >= 0.8) return { label: "良好", classes: "text-success" };
  if (ratio >= 0.6) return { label: "一般", classes: "text-warning" };
  return { label: "偏弱", classes: "text-danger" };
}

/** 评分总分与分维度（docs/20 §3.1 ScoreDisplay）：缺失分显示 —，不把缺失分画成 0。 */
export function ScoreDisplay({ score, max = 100, dimensions, className }: ScoreDisplayProps) {
  if (isNullValue(score)) {
    return <span className={cn("text-muted-foreground", className)}>{NULL_DISPLAY}</span>;
  }
  const ratio = max > 0 ? score / max : 0;
  const band = bandOf(ratio);
  return (
    <div className={cn("flex flex-col gap-2", className)}>
      <div className="inline-flex items-baseline gap-2">
        <span className="text-xl font-semibold text-foreground">{score}</span>
        <span className="text-xs text-muted-foreground">/ {max}</span>
        <span className={cn("text-xs font-medium", band.classes)}>{band.label}</span>
      </div>
      {dimensions?.length ? (
        <ul className="flex flex-col gap-1">
          {dimensions.map((dim) => (
            <li key={dim.label} className="flex items-center justify-between gap-4 text-xs">
              <span className="text-muted-foreground">{dim.label}</span>
              {isNullValue(dim.value) ? (
                <span className="text-muted-foreground">{NULL_DISPLAY}</span>
              ) : (
                <span className="text-foreground">{dim.value}</span>
              )}
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
