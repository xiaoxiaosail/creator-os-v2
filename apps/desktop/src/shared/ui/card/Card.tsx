import type { HTMLAttributes, ReactNode } from "react";
import { cn } from "../../lib/cn";

export interface CardProps extends HTMLAttributes<HTMLDivElement> {
  header?: ReactNode;
  footer?: ReactNode;
  /** 交互卡片：hover 抬升、可聚焦、可点击（docs/20 §2 Card）。 */
  interactive?: boolean;
  selected?: boolean;
}

/** 内容容器（docs/20 §2 Card、docs/03 §9.4）：header / body / footer 分段。 */
export function Card({ header, footer, interactive = false, selected = false, className, children, ...rest }: CardProps) {
  return (
    <div
      className={cn(
        "flex flex-col rounded-lg border border-border bg-surface",
        interactive && "cursor-pointer transition-shadow hover:shadow-overlay focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40",
        selected && "border-primary/50 bg-primary-soft/30",
        className,
      )}
      {...rest}
    >
      {header ? <div className="border-b border-border px-4 py-3">{header}</div> : null}
      <div className="flex-1 px-4 py-3">{children}</div>
      {footer ? <div className="border-t border-border px-4 py-3">{footer}</div> : null}
    </div>
  );
}
