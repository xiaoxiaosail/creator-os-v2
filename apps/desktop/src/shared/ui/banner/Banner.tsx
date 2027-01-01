import { useState, type ReactNode } from "react";
import { AlertCircle, AlertTriangle, CheckCircle, Info, X } from "lucide-react";
import { cn } from "../../lib/cn";

export type BannerType = "info" | "success" | "warning" | "danger" | "neutral";

export interface BannerProps {
  type?: BannerType;
  title: ReactNode;
  description?: ReactNode;
  actionLabel?: string;
  onAction?: () => void;
  dismissible?: boolean;
  onDismiss?: () => void;
  className?: string;
}

const typeMeta: Record<BannerType, { icon: typeof Info; bar: string; iconColor: string }> = {
  info: { icon: Info, bar: "bg-info", iconColor: "text-info" },
  success: { icon: CheckCircle, bar: "bg-success", iconColor: "text-success" },
  warning: { icon: AlertTriangle, bar: "bg-warning", iconColor: "text-warning" },
  danger: { icon: AlertCircle, bar: "bg-danger", iconColor: "text-danger" },
  neutral: { icon: Info, bar: "bg-surface-2", iconColor: "text-muted-foreground" },
};

/**
 * 页面内提示条（docs/20 §2 Banner、docs/05 §10.8）：NAS 离线 / 只读 / 审批失效等场景；
 * 不阻断路由，本地功能继续可用。
 */
export function Banner({
  type = "info",
  title,
  description,
  actionLabel,
  onAction,
  dismissible = false,
  onDismiss,
  className,
}: BannerProps) {
  const [dismissed, setDismissed] = useState(false);
  if (dismissed) return null;

  const meta = typeMeta[type];
  const Icon = meta.icon;

  const dismiss = () => {
    setDismissed(true);
    onDismiss?.();
  };

  return (
    <div
      role={type === "danger" ? "alert" : "status"}
      className={cn("flex items-start gap-3 rounded-md border border-border bg-surface px-4 py-3", className)}
    >
      <span aria-hidden="true" className={cn("mt-1 h-8 w-1 rounded-full", meta.bar)} />
      <Icon className={cn("mt-0.5 h-4 w-4 shrink-0", meta.iconColor)} aria-hidden="true" />
      <div className="flex-1">
        <p className="text-sm font-medium text-foreground">{title}</p>
        {description ? <p className="mt-0.5 text-xs text-muted-foreground">{description}</p> : null}
        {actionLabel ? (
          <button type="button" onClick={onAction} className="mt-1.5 text-xs font-medium text-primary hover:underline">
            {actionLabel}
          </button>
        ) : null}
      </div>
      {dismissible ? (
        <button
          type="button"
          aria-label="关闭提示条"
          onClick={dismiss}
          className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
        >
          <X className="h-3.5 w-3.5" aria-hidden="true" />
        </button>
      ) : null}
    </div>
  );
}
