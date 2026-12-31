import type { HTMLAttributes } from "react";
import { X } from "lucide-react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "../../lib/cn";

const badgeVariants = cva(
  "inline-flex items-center gap-1.5 rounded-sm px-2 py-0.5 text-xs font-medium",
  {
    variants: {
      variant: {
        neutral: "bg-surface-2 text-secondary",
        primary: "bg-primary-soft text-primary",
        success: "bg-success/10 text-success",
        warning: "bg-warning/10 text-warning",
        danger: "bg-danger/10 text-danger",
        info: "bg-info/10 text-info",
      },
    },
    defaultVariants: { variant: "neutral" },
  },
);

export interface BadgeProps
  extends HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {
  /** 左侧状态圆点（状态不只靠颜色时配合文案 / 图标使用）。 */
  dot?: boolean;
  /** 可关闭标签（docs/20 §2 Badge / Tag）。 */
  closable?: boolean;
  onClose?: () => void;
}

/** 通用状态徽标 / 标签；业务状态枚举统一走 StatusBadge，不在页面自造颜色。 */
export function Badge({ className, variant, dot = false, closable = false, onClose, children, ...rest }: BadgeProps) {
  return (
    <span className={cn(badgeVariants({ variant }), className)} {...rest}>
      {dot ? <span className="h-1.5 w-1.5 rounded-full bg-current" aria-hidden="true" /> : null}
      {children}
      {closable ? (
        <button
          type="button"
          aria-label="关闭标签"
          onClick={onClose}
          className="ml-0.5 inline-flex h-3.5 w-3.5 items-center rounded-sm hover:bg-surface-2"
        >
          <X className="h-3 w-3" aria-hidden="true" />
        </button>
      ) : null}
    </span>
  );
}
