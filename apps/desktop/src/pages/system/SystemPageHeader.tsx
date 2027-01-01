import type { ReactNode } from "react";

interface SystemPageHeaderProps {
  title: string;
  description?: string;
  action?: ReactNode;
}

/** 系统管理页面标题区（docs/03 §5.13、docs/20 §2 Card 头部）。 */
export function SystemPageHeader({ title, description, action }: SystemPageHeaderProps) {
  return (
    <div className="mb-4 flex items-start justify-between gap-3">
      <div>
        <h2 className="text-base font-medium text-foreground">{title}</h2>
        {description ? <p className="mt-1 text-xs text-muted-foreground">{description}</p> : null}
      </div>
      {action}
    </div>
  );
}
