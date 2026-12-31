import type { InputHTMLAttributes, ReactNode } from "react";
import { cn } from "../../lib/cn";

export interface RadioProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type"> {
  checked: boolean;
  label?: ReactNode;
  description?: ReactNode;
}

/** 单选框（docs/20 §2 Checkbox / Radio / Switch）。 */
export function Radio({ className, checked, label, description, disabled, ...rest }: RadioProps) {
  return (
    <label className={cn("inline-flex items-start gap-2.5", disabled && "cursor-not-allowed opacity-50", className)}>
      <input type="radio" checked={checked} disabled={disabled} className="peer sr-only" {...rest} />
      <span
        aria-hidden="true"
        className={cn(
          "mt-0.5 inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-primary/40",
          checked ? "border-primary" : "border-border bg-background",
        )}
      >
        {checked ? <span className="h-2 w-2 rounded-full bg-primary" /> : null}
      </span>
      {label || description ? (
        <span className="flex flex-col gap-0.5">
          {label ? <span className="text-sm text-foreground">{label}</span> : null}
          {description ? <span className="text-xs text-muted-foreground">{description}</span> : null}
        </span>
      ) : null}
    </label>
  );
}
