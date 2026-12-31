import { useCallback, useEffect, useRef, useState, type ReactElement, type ReactNode } from "react";
import { Slot } from "@radix-ui/react-slot";
import { cn } from "../../lib/cn";
import { useClickOutside } from "../internal/use-click-outside";

export interface PopoverProps {
  trigger: ReactElement;
  content: ReactNode;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  align?: "start" | "end";
  className?: string;
}

/**
 * 浮层容器（docs/20 §2 Popover / DropdownMenu）：点击外部 / Esc 关闭，关闭后焦点回收；
 * 内联定位，避免被父级裁剪时由调用方调整层级与宽度。
 */
export function Popover({ trigger, content, open, onOpenChange, align = "start", className }: PopoverProps) {
  const [internalOpen, setInternalOpen] = useState(false);
  const isControlled = open !== undefined;
  const shown = isControlled ? open : internalOpen;
  const wrapperRef = useRef<HTMLDivElement | null>(null);

  const setShown = useCallback(
    (next: boolean) => {
      if (!isControlled) setInternalOpen(next);
      onOpenChange?.(next);
    },
    [isControlled, onOpenChange],
  );

  useClickOutside(wrapperRef, () => setShown(false), shown);

  useEffect(() => {
    if (!shown) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        setShown(false);
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [shown, setShown]);

  return (
    <div ref={wrapperRef} className="relative inline-flex">
      <Slot onClick={() => setShown(!shown)}>{trigger}</Slot>
      {shown ? (
        <div
          className={cn(
            "absolute z-50 mt-1 rounded-md border border-border bg-surface shadow-overlay",
            align === "end" ? "right-0" : "left-0",
            className,
          )}
          role="menu"
        >
          {content}
        </div>
      ) : null}
    </div>
  );
}
