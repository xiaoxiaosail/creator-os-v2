import { forwardRef, type TextareaHTMLAttributes } from "react";
import { cn } from "../../lib/cn";

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  error?: boolean;
  /** 是否展示字数统计（配合 maxLength）。 */
  showCount?: boolean;
}

/** 多行输入框（docs/20 §2 Textarea）；autoResize 由调用方按行高接入，本组件不做业务自适应。 */
export const Textarea = forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ className, error = false, showCount = false, maxLength, value, ...rest }, ref) => {
    const length = typeof value === "string" ? value.length : 0;
    return (
      <div className="flex flex-col gap-1">
        <textarea
          ref={ref}
          value={value ?? ""}
          maxLength={maxLength}
          aria-invalid={error || undefined}
          className={cn(
            "w-full rounded-md border bg-background px-3 py-2 text-sm text-foreground outline-none transition-colors placeholder:text-muted-foreground focus-within:ring-2 focus-within:ring-primary/40 disabled:cursor-not-allowed disabled:opacity-50",
            error ? "border-danger" : "border-border",
            className,
          )}
          {...rest}
        />
        {showCount ? (
          <span className="text-xs text-muted-foreground">
            {length}
            {maxLength ? ` / ${maxLength}` : ""}
          </span>
        ) : null}
      </div>
    );
  },
);
Textarea.displayName = "Textarea";
