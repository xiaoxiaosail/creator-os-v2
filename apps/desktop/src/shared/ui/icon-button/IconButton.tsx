import { forwardRef, type ButtonHTMLAttributes } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "../../lib/cn";
import { Tooltip } from "../tooltip/Tooltip";

const iconButtonVariants = cva(
  "inline-flex items-center justify-center rounded-md transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40 focus-visible:ring-offset-1 disabled:pointer-events-none disabled:opacity-50",
  {
    variants: {
      variant: {
        default: "text-secondary hover:bg-surface-2",
        primary: "bg-primary-soft text-primary hover:bg-primary/10",
        danger: "text-danger hover:bg-danger/10",
      },
      size: {
        sm: "h-8 w-8",
        md: "h-9 w-9",
        lg: "h-10 w-10",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "md",
    },
  },
);

export interface IconButtonProps
  extends ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof iconButtonVariants> {
  /** 无障碍名称（必填，docs/20 §6、docs/05 §11.6：图标按钮必须有文本标签）。 */
  "aria-label": string;
  /** 按钮提示文案；同时作为 Tooltip 内容。 */
  tooltip?: string;
}

/**
 * 图标按钮（docs/20 §2 IconButton）：必须提供 aria-label 与 Tooltip；
 * 不能只靠颜色或图标传达含义。
 */
export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(
  ({ className, variant, size, tooltip, children, ...rest }, ref) => {
    const button = (
      <button ref={ref} type="button" className={cn(iconButtonVariants({ variant, size }), className)} {...rest}>
        {children}
      </button>
    );
    if (!tooltip) return button;
    return (
      <Tooltip content={tooltip}>
        {button}
      </Tooltip>
    );
  },
);
IconButton.displayName = "IconButton";
