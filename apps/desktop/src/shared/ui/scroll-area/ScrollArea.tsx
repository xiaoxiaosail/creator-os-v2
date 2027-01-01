import type { ReactNode } from "react";
import { cn } from "../../lib/cn";

export interface ScrollAreaProps {
  children: ReactNode;
  maxHeight?: number | string;
  className?: string;
}

/** 自定义滚动区域（docs/20 §2 ScrollArea）：保持滚动条一致，内容超出时纵向滚动。 */
export function ScrollArea({ children, maxHeight, className }: ScrollAreaProps) {
  return (
    <div
      className={cn("overflow-y-auto", className)}
      style={maxHeight !== undefined ? { maxHeight: typeof maxHeight === "number" ? `${maxHeight}px` : maxHeight } : undefined}
    >
      {children}
    </div>
  );
}
