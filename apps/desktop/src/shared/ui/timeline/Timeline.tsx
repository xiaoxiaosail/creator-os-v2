import type { ReactNode } from "react";
import { cn } from "../../lib/cn";

export type TimelineStatus = "done" | "current" | "upcoming" | "error";

export interface TimelineItem {
  id: string;
  title: ReactNode;
  description?: ReactNode;
  time?: string;
  status: TimelineStatus;
}

const dotClasses: Record<TimelineStatus, string> = {
  done: "bg-success",
  current: "bg-primary",
  upcoming: "bg-surface-2 border border-border",
  error: "bg-danger",
};

/** 时间线（docs/20 §2 Timeline）：审计、阶段历史、任务步骤。 */
export function Timeline({ items, className }: { items: TimelineItem[]; className?: string }) {
  return (
    <ol className={cn("flex flex-col gap-4", className)}>
      {items.map((item, index) => (
        <li key={item.id} className="relative flex gap-3">
          {index < items.length - 1 ? (
            <span aria-hidden="true" className="absolute left-[5px] top-4 h-full w-px bg-border" />
          ) : null}
          <span aria-hidden="true" className={cn("mt-1 h-2.5 w-2.5 shrink-0 rounded-full", dotClasses[item.status])} />
          <div className="flex flex-1 flex-col gap-0.5">
            <div className="flex items-center justify-between gap-3">
              <p className="text-sm font-medium text-foreground">{item.title}</p>
              {item.time ? <span className="text-xs text-muted-foreground">{item.time}</span> : null}
            </div>
            {item.description ? <p className="text-xs text-muted-foreground">{item.description}</p> : null}
          </div>
        </li>
      ))}
    </ol>
  );
}
