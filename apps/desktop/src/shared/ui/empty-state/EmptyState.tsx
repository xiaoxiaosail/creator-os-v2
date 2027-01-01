import type { ReactNode } from "react";
import { Inbox } from "lucide-react";

export interface EmptyStateProps {
  title: string;
  description?: string;
  action?: ReactNode;
  /** 自定义图标；默认收件箱图标。 */
  icon?: ReactNode;
  className?: string;
}

/** 空状态（docs/20 §2 EmptyState、docs/05 §10.4）：说明为什么空 + 主要入口，不填充假数据。 */
export function EmptyState({ title, description, action, icon, className }: EmptyStateProps) {
  return (
    <div className={`flex flex-col items-center gap-2 rounded-lg border border-dashed border-border bg-surface px-6 py-10 text-center ${className ?? ""}`}>
      {icon ?? <Inbox className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
      <p className="text-sm font-medium text-foreground">{title}</p>
      {description ? <p className="max-w-sm text-xs text-muted-foreground">{description}</p> : null}
      {action ? <div className="mt-2">{action}</div> : null}
    </div>
  );
}
