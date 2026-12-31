import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { cn } from "../../lib/cn";
import { useFocusTrap, useScrollLock } from "../internal/dom";

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  description?: ReactNode;
  size?: "sm" | "md" | "lg";
  footer?: ReactNode;
  children: ReactNode;
  /** 点击遮罩是否关闭（dirtyGuard 场景由调用方设为 false 并自行拦截）。 */
  closeOnOverlay?: boolean;
}

const sizeClasses = {
  sm: "max-w-md",
  md: "max-w-lg",
  lg: "max-w-2xl",
};

/**
 * 模态对话框（docs/20 §2 Dialog、docs/05 §11.5）：打开焦点锁定、Esc 关闭、关闭焦点回收；
 * 未保存保护由调用方通过 onClose / closeOnOverlay 接入。
 */
export function Dialog({ open, onClose, title, description, size = "md", footer, children, closeOnOverlay = true }: DialogProps) {
  const panelRef = useFocusTrap<HTMLDivElement>({ active: open, onEscape: onClose });
  useScrollLock(open);

  if (!open) return null;

  return createPortal(
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
      <div
        className="absolute inset-0 bg-foreground/30"
        aria-hidden="true"
        onClick={() => closeOnOverlay && onClose()}
      />
      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-label={typeof title === "string" ? title : undefined}
        className={cn("relative flex max-h-[80vh] w-full flex-col rounded-lg border border-border bg-surface shadow-overlay", sizeClasses[size])}
      >
        <header className="flex items-start gap-3 border-b border-border px-5 py-4">
          <div className="flex-1">
            <h2 className="text-lg font-semibold text-foreground">{title}</h2>
            {description ? <p className="mt-1 text-sm text-muted-foreground">{description}</p> : null}
          </div>
          <button
            type="button"
            aria-label="关闭对话框"
            onClick={onClose}
            className="inline-flex h-8 w-8 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </header>
        <div className="flex-1 overflow-y-auto px-5 py-4">{children}</div>
        {footer ? <footer className="flex items-center justify-end gap-2 border-t border-border px-5 py-3">{footer}</footer> : null}
      </div>
    </div>,
    document.body,
  );
}
