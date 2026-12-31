import { forwardRef, useEffect, type InputHTMLAttributes, type ReactNode, useRef } from "react";
import { Check, Minus } from "lucide-react";
import { cn } from "../../lib/cn";

export interface CheckboxProps extends InputHTMLAttributes<HTMLInputElement> {
  checked: boolean;
  /** 半选状态（docs/20 §2 Checkbox）。 */
  indeterminate?: boolean;
  label?: ReactNode;
  description?: ReactNode;
}

/** 复选框（docs/20 §2 Checkbox / Radio / Switch）：原生 input 保持可访问性，视觉层自定义。 */
export const Checkbox = forwardRef<HTMLInputElement, CheckboxProps>(
  ({ className, checked, indeterminate = false, label, description, disabled, ...rest }, externalRef) => {
    const innerRef = useRef<HTMLInputElement | null>(null);
    const setRef = (node: HTMLInputElement | null) => {
      innerRef.current = node;
      if (typeof externalRef === "function") externalRef(node);
      else if (externalRef) externalRef.current = node;
    };

    useEffect(() => {
      if (innerRef.current) innerRef.current.indeterminate = indeterminate;
    }, [indeterminate]);

    return (
      <label className={cn("inline-flex items-start gap-2.5", disabled && "cursor-not-allowed opacity-50", className)}>
        <input
          ref={setRef}
          type="checkbox"
          checked={checked}
          disabled={disabled}
          className="peer sr-only"
          {...rest}
        />
        <span
          aria-hidden="true"
          className={cn(
            "mt-0.5 inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-sm border transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-primary/40",
            checked || indeterminate ? "border-primary bg-primary text-primary-foreground" : "border-border bg-background",
          )}
        >
          {indeterminate ? <Minus className="h-3 w-3" /> : checked ? <Check className="h-3 w-3" /> : null}
        </span>
        {label || description ? (
          <span className="flex flex-col gap-0.5">
            {label ? <span className="text-sm text-foreground">{label}</span> : null}
            {description ? <span className="text-xs text-muted-foreground">{description}</span> : null}
          </span>
        ) : null}
      </label>
    );
  },
);
Checkbox.displayName = "Checkbox";
