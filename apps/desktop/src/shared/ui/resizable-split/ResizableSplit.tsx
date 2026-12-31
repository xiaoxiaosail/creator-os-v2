import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { cn } from "../../lib/cn";

export interface ResizableSplitProps {
  left: ReactNode;
  right: ReactNode;
  defaultLeft?: number;
  minLeft?: number;
  maxLeft?: number;
  /** 传入后把左栏宽度持久化到 localStorage（docs/20 §2 ResizableSplit）。 */
  persistKey?: string;
  className?: string;
}

/** 可拖拽分栏（docs/20 §2 ResizableSplit）：主区 + 右侧面板；提供键盘替代（方向键调整）。 */
export function ResizableSplit({
  left,
  right,
  defaultLeft = 320,
  minLeft = 200,
  maxLeft = 640,
  persistKey,
  className,
}: ResizableSplitProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const dragState = useRef<{ startX: number; startWidth: number } | null>(null);
  const [leftWidth, setLeftWidth] = useState(() => {
    if (persistKey && typeof window !== "undefined") {
      const saved = window.localStorage.getItem(persistKey);
      const parsed = saved ? Number(saved) : NaN;
      if (Number.isFinite(parsed) && parsed > 0) return parsed;
    }
    return defaultLeft;
  });

  const clamp = useCallback(
    (width: number) => Math.min(maxLeft, Math.max(minLeft, width)),
    [minLeft, maxLeft],
  );

  useEffect(() => {
    if (persistKey) window.localStorage.setItem(persistKey, String(leftWidth));
  }, [leftWidth, persistKey]);

  useEffect(() => {
    if (!dragState.current) return;
    const onMove = (event: PointerEvent) => {
      const start = dragState.current;
      if (!start) return;
      setLeftWidth(clamp(start.startWidth + (event.clientX - start.startX)));
    };
    const onUp = () => {
      dragState.current = null;
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
  }, [clamp]);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      setLeftWidth((w) => clamp(w - 16));
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      setLeftWidth((w) => clamp(w + 16));
    }
  };

  return (
    <div ref={containerRef} className={cn("flex h-full overflow-hidden", className)}>
      <div style={{ width: `${leftWidth}px` }} className="h-full shrink-0 overflow-y-auto">
        {left}
      </div>
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="调整分栏宽度"
        onPointerDown={(event) => {
          dragState.current = { startX: event.clientX, startWidth: leftWidth };
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onKeyDown={onKeyDown}
        className="w-1 shrink-0 cursor-col-resize bg-border hover:bg-primary/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40"
      />
      <div className="h-full min-w-0 flex-1 overflow-y-auto">{right}</div>
    </div>
  );
}
