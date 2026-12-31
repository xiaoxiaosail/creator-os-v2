import type { ReactElement, ReactNode } from "react";
import { cn } from "../../lib/cn";

type TooltipSide = "top" | "bottom" | "left" | "right";

const sideClasses: Record<TooltipSide, string> = {
  top: "bottom-full left-1/2 mb-2 -translate-x-1/2",
  bottom: "top-full left-1/2 mt-2 -translate-x-1/2",
  left: "right-full top-1/2 mr-2 -translate-y-1/2",
  right: "left-full top-1/2 ml-2 -translate-y-1/2",
};

export interface TooltipProps {
  /** 提示文本；为空时不渲染浮层。 */
  content: ReactNode;
  side?: TooltipSide;
  children: ReactElement;
}

/**
 * 轻量提示（docs/20 §2 Tooltip、docs/05 §11.6）：hover 与键盘 focus 均可触发；
 * 纯 CSS 定位，不依赖外部浮层库。复杂浮层请用 Popover / DropdownMenu。
 */
export function Tooltip({ content, side = "top", children }: TooltipProps) {
  if (!content) return children;
  return (
    <span className="group relative inline-flex">
      {children}
      <span
        role="tooltip"
        className={cn(
          "pointer-events-none absolute z-50 hidden whitespace-nowrap rounded-md border border-border bg-foreground px-2 py-1 text-xs font-normal text-background shadow-overlay group-hover:block group-focus-visible:block",
          sideClasses[side],
        )}
      >
        {content}
      </span>
    </span>
  );
}
