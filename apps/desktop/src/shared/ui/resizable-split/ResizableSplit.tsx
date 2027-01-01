import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { cn } from "../../lib/cn";
import { readStorage, writeStorage } from "../../lib/storage";

export interface ResizableSplitProps {
  left: ReactNode;
  right: ReactNode;
  /**
   * 固定宽度栏所在方向（docs/20 §2 ResizableSplit）。
   * - "left"（默认）：左栏固定宽度，右栏自适应；
   * - "right"：右栏固定宽度（如项目工作台右侧上下文面板），左栏自适应。
   */
  side?: "left" | "right";
  defaultLeft?: number;
  minLeft?: number;
  maxLeft?: number;
  /** 传入后把固定栏宽度持久化到 localStorage（docs/20 §2 ResizableSplit、docs/05 §13.5）。 */
  persistKey?: string;
  className?: string;
}

/** 可拖拽分栏：主区 + 固定侧栏；提供键盘替代（方向键调整），宽度按 persistKey 记忆。 */
export function ResizableSplit({
  left,
  right,
  side = "left",
  defaultLeft = 320,
  minLeft = 200,
  maxLeft = 640,
  persistKey,
  className,
}: ResizableSplitProps) {
  const dragState = useRef<{ startX: number; startWidth: number } | null>(null);
  const [fixedWidth, setFixedWidth] = useState(() => {
    if (persistKey) {
      const saved = readStorage(persistKey);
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
    if (persistKey) writeStorage(persistKey, String(fixedWidth));
  }, [fixedWidth, persistKey]);

  useEffect(() => {
    if (!dragState.current) return;
    const onMove = (event: PointerEvent) => {
      const start = dragState.current;
      if (!start) return;
      setFixedWidth(clamp(start.startWidth + (event.clientX - start.startX)));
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
      setFixedWidth((w) => clamp(w - 16));
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      setFixedWidth((w) => clamp(w + 16));
    }
  };

  const separator = (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label="调整分栏宽度"
      onPointerDown={(event) => {
        dragState.current = { startX: event.clientX, startWidth: fixedWidth };
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onKeyDown={onKeyDown}
      className="w-1 shrink-0 cursor-col-resize bg-border hover:bg-primary/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40"
    />
  );

  const fixedPane = (
    <div style={{ width: `${fixedWidth}px` }} className="h-full shrink-0 overflow-y-auto">
      {side === "right" ? right : left}
    </div>
  );
  const flexiblePane = (
    <div className="h-full min-w-0 flex-1 overflow-y-auto">
      {side === "right" ? left : right}
    </div>
  );

  return (
    <div className={cn("flex h-full overflow-hidden", className)}>
      {side === "left" ? (
        <>
          {fixedPane}
          {separator}
          {flexiblePane}
        </>
      ) : (
        <>
          {flexiblePane}
          {separator}
          {fixedPane}
        </>
      )}
    </div>
  );
}
