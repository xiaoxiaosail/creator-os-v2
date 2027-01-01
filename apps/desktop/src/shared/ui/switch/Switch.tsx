import type { ButtonHTMLAttributes } from "react";
import { cn } from "../../lib/cn";

export interface SwitchProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "onChange"> {
  checked: boolean;
  onCheckedChange?: (checked: boolean) => void;
  label?: string;
}

/** 开关（docs/20 §2 Checkbox / Radio / Switch）：role=switch，切换立即生效，保存反馈由调用方给出。 */
export function Switch({ checked, onCheckedChange, label, disabled, className, ...rest }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onCheckedChange?.(!checked)}
      className={cn(
        "inline-flex h-5 w-9 items-center rounded-full px-0.5 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40 disabled:pointer-events-none disabled:opacity-50",
        checked ? "bg-primary" : "bg-surface-2",
        className,
      )}
      {...rest}
    >
      <span
        aria-hidden="true"
        className={cn("h-4 w-4 rounded-full bg-background shadow transition-transform", checked && "translate-x-4")}
      />
    </button>
  );
}
