import { forwardRef, type InputHTMLAttributes, type ReactNode } from "react";
import { X } from "lucide-react";
import { cn } from "../../lib/cn";

export interface InputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "prefix"> {
  /** 校验失败：红边 + 错误文案由 HelpText 紧邻展示（docs/20 §2 Input、§5）。 */
  error?: boolean;
  /** 是否显示清除按钮。 */
  clearable?: boolean;
  onClear?: () => void;
  prefix?: ReactNode;
  suffix?: ReactNode;
}

/** 单行输入框（docs/20 §2 Input）；不含业务校验规则，校验由表单层接入。 */
export const Input = forwardRef<HTMLInputElement, InputProps>(
  ({ className, error = false, clearable = false, onClear, prefix, suffix, value, ...rest }, ref) => {
    return (
      <div
        className={cn(
          "flex h-9 items-center gap-2 rounded-md border bg-background px-3 transition-colors focus-within:ring-2 focus-within:ring-primary/40",
          error ? "border-danger" : "border-border",
        )}
      >
        {prefix ? <span className="inline-flex shrink-0 text-muted-foreground">{prefix}</span> : null}
        <input
          ref={ref}
          value={value ?? ""}
          className={cn("w-full bg-transparent text-sm text-foreground outline-none placeholder:text-muted-foreground disabled:cursor-not-allowed disabled:opacity-50", className)}
          aria-invalid={error || undefined}
          {...rest}
        />
        {clearable && value ? (
          <button
            type="button"
            aria-label="清空输入"
            onClick={onClear}
            className="inline-flex shrink-0 text-muted-foreground hover:text-foreground"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        ) : null}
        {suffix ? <span className="inline-flex shrink-0 text-muted-foreground">{suffix}</span> : null}
      </div>
    );
  },
);
Input.displayName = "Input";
