import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { cn } from "../../lib/cn";
import { useFocusTrap, useScrollLock } from "../internal/dom";

export interface DrawerProps {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  description?: ReactNode;
  side?: "right" | "left";
  width?: number;
  footer?: ReactNode;
  children: ReactNode;
  closeOnOverlay?: boolean;
}

/**
 * 侧边抽屉（docs/20 §2 Drawer）：用于详情 / 审核 / 审批；Esc / 点击遮罩可关闭，
 * 焦点移入、关闭回收；右侧面板打开不改变焦点由调用方控制。
 */
export function Drawer({
  open,
  onClose,
  title,
  description,
  side = "right",
  width = 360,
  footer,
  children,
  closeOnOverlay = true,
}: DrawerProps) {
  const panelRef = useFocusTrap<HTMLDivElement>({ active: open, onEscape: onClose });
  useScrollLock(open);

  if (!open) return null;

  return createPortal(
    <div className="fixed inset-0 z-50">
      <div
        className="absolute inset-0 bg-foreground/30"
        aria-hidden="true"
        onClick={() => closeOnOverlay && onClose()}
      />
      <aside
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-label={typeof title === "string" ? title : undefined}
        style={{ width: `${width}px` }}
        className={cn(
          "absolute top-0 flex h-full flex-col border-border bg-surface shadow-overlay",
          side === "right" ? "right-0 border-l" : "left-0 border-r",
        )}
      >
        <header className="flex items-start gap-3 border-b border-border px-5 py-4">
          <div className="flex-1">
            <h2 className="text-lg font-semibold text-foreground">{title}</h2>
            {description ? <p className="mt-1 text-sm text-muted-foreground">{description}</p> : null}
          </div>
          <button
            type="button"
            aria-label="关闭抽屉"
            onClick={onClose}
            className="inline-flex h-8 w-8 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </header>
        <div className="flex-1 overflow-y-auto px-5 py-4">{children}</div>
        {footer ? <footer className="flex items-center justify-end gap-2 border-t border-border px-5 py-3">{footer}</footer> : null}
      </aside>
    </div>,
    document.body,
  );
}
