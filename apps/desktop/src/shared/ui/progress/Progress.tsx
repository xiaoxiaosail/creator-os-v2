import { cn } from "../../lib/cn";
import { isNullValue } from "../internal/null";

export interface ProgressProps {
  /** 0–100；null 表示不确定态（docs/20 §2 Progress：不用假进度）。 */
  value: number | null | undefined;
  label?: string;
  className?: string;
}

/** 进度条（docs/20 §2 Progress）：无法估算进度时展示不确定动画，不伪造百分比。 */
export function Progress({ value, label, className }: ProgressProps) {
  const indeterminate = isNullValue(value);
  const percent = indeterminate ? 0 : Math.min(100, Math.max(0, value));

  return (
    <div className={cn("flex flex-col gap-1", className)}>
      {label ? (
        <div className="flex items-center justify-between text-xs">
          <span className="text-secondary">{label}</span>
          {indeterminate ? <span className="text-muted-foreground">处理中…</span> : <span className="text-muted-foreground">{percent}%</span>}
        </div>
      ) : null}
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={indeterminate ? undefined : percent}
        className="h-2 overflow-hidden rounded-full bg-surface-2"
      >
        {indeterminate ? (
          <div className="h-full w-2/5 animate-pulse rounded-full bg-primary" />
        ) : (
          <div className="h-full rounded-full bg-primary transition-all" style={{ width: `${percent}%` }} />
        )}
      </div>
    </div>
  );
}
