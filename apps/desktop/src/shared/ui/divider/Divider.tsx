import { cn } from "../../lib/cn";

export interface DividerProps {
  orientation?: "horizontal" | "vertical";
  /** 分隔线中间的可选文案（仅水平方向）。 */
  label?: string;
  className?: string;
}

/** 分隔线（docs/20 §2 Divider / Separator）。 */
export function Divider({ orientation = "horizontal", label, className }: DividerProps) {
  if (orientation === "vertical") {
    return <span aria-hidden="true" className={cn("h-6 w-px bg-border", className)} />;
  }
  if (label) {
    return (
      <div className={cn("flex items-center gap-3", className)} role="separator">
        <span className="h-px flex-1 bg-border" aria-hidden="true" />
        <span className="text-xs text-muted-foreground">{label}</span>
        <span className="h-px flex-1 bg-border" aria-hidden="true" />
      </div>
    );
  }
  return <hr className={cn("border-t border-border", className)} />;
}
