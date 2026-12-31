import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { AlertCircle, AlertTriangle, CheckCircle, Info, X } from "lucide-react";
import { cn } from "../../lib/cn";

export type ToastType = "success" | "error" | "info" | "warning";

export interface ToastAction {
  label: string;
  onClick: () => void;
}

export interface ToastOptions {
  title: string;
  description?: string;
  action?: ToastAction;
  /** 毫秒；error 默认不自动消失（docs/05 §10.2）。 */
  duration?: number;
  dismissible?: boolean;
}

export interface ToastItem extends Required<Omit<ToastOptions, "description" | "action" | "duration">> {
  id: string;
  type: ToastType;
  description?: string;
  action?: ToastAction;
  duration?: number;
}

interface ToastApi {
  toast: (type: ToastType, options: ToastOptions) => string;
  success: (title: string, options?: Partial<ToastOptions>) => void;
  error: (title: string, options?: Partial<ToastOptions>) => void;
  info: (title: string, options?: Partial<ToastOptions>) => void;
  warning: (title: string, options?: Partial<ToastOptions>) => void;
  dismiss: (id: string) => void;
}

const ToastContext = createContext<ToastApi | null>(null);

const MAX_VISIBLE = 3;
const DEFAULT_DURATION = 4000;
const ACTION_DURATION = 8000;

const typeMeta: Record<ToastType, { icon: typeof Info; classes: string }> = {
  success: { icon: CheckCircle, classes: "text-success" },
  error: { icon: AlertCircle, classes: "text-danger" },
  info: { icon: Info, classes: "text-info" },
  warning: { icon: AlertTriangle, classes: "text-warning" },
};

/** Toast 全局状态（docs/20 §2 Toast、docs/05 §10.2）：右下角、最多 3 条、错误强提醒不自动消失。 */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const idRef = useRef(0);

  const dismiss = useCallback((id: string) => {
    setToasts((list) => list.filter((item) => item.id !== id));
  }, []);

  const toast = useCallback(
    (type: ToastType, options: ToastOptions) => {
      idRef.current += 1;
      const id = `toast-${idRef.current}`;
      const duration = options.duration ?? (type === "error" ? undefined : options.action ? ACTION_DURATION : DEFAULT_DURATION);
      setToasts((list) => [
        ...list,
        {
          id,
          type,
          title: options.title,
          description: options.description,
          action: options.action,
          duration,
          dismissible: options.dismissible ?? true,
        },
      ]);
      return id;
    },
    [],
  );

  const api = useMemo<ToastApi>(
    () => ({
      toast,
      dismiss,
      success: (title, options) => toast("success", { title, ...options }),
      error: (title, options) => toast("error", { title, ...options }),
      info: (title, options) => toast("info", { title, ...options }),
      warning: (title, options) => toast("warning", { title, ...options }),
    }),
    [toast, dismiss],
  );

  return (
    <ToastContext.Provider value={api}>
      {children}
      {createPortal(
        <ToastViewport toasts={toasts} onDismiss={dismiss} />,
        document.body,
      )}
    </ToastContext.Provider>
  );
}

function ToastViewport({ toasts, onDismiss }: { toasts: ToastItem[]; onDismiss: (id: string) => void }) {
  const visible = toasts.slice(0, MAX_VISIBLE);
  return (
    <div
      aria-label="通知提示"
      className="pointer-events-none fixed bottom-8 right-4 z-[60] flex w-[420px] max-w-[calc(100vw-2rem)] flex-col gap-2"
    >
      {visible.map((item) => (
        <ToastCard key={item.id} toast={item} onDismiss={onDismiss} />
      ))}
    </div>
  );
}

function ToastCard({ toast: item, onDismiss }: { toast: ToastItem; onDismiss: (id: string) => void }) {
  const meta = typeMeta[item.type];
  const Icon = meta.icon;
  const isError = item.type === "error";

  useEffect(() => {
    if (!item.duration) return;
    const timer = setTimeout(() => onDismiss(item.id), item.duration);
    return () => clearTimeout(timer);
  }, [item.duration, item.id, onDismiss]);

  return (
    <div
      role={isError ? "alert" : "status"}
      className="pointer-events-auto flex items-start gap-3 rounded-md border border-border bg-surface p-3 shadow-overlay"
    >
      <Icon className={cn("mt-0.5 h-4 w-4 shrink-0", meta.classes)} aria-hidden="true" />
      <div className="flex-1">
        <p className="text-sm font-medium text-foreground">{item.title}</p>
        {item.description ? <p className="mt-0.5 text-xs text-muted-foreground">{item.description}</p> : null}
        {item.action ? (
          <button
            type="button"
            onClick={() => {
              item.action?.onClick();
              onDismiss(item.id);
            }}
            className="mt-1.5 text-xs font-medium text-primary hover:underline"
          >
            {item.action.label}
          </button>
        ) : null}
      </div>
      {item.dismissible ? (
        <button
          type="button"
          aria-label="关闭提示"
          onClick={() => onDismiss(item.id)}
          className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
        >
          <X className="h-3.5 w-3.5" aria-hidden="true" />
        </button>
      ) : null}
    </div>
  );
}

/** 读取 Toast API；须在 ToastProvider 内使用。 */
export function useToast(): ToastApi {
  const context = useContext(ToastContext);
  if (!context) throw new Error("useToast 必须在 ToastProvider 内使用");
  return context;
}
