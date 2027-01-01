import { cn } from "../../lib/cn";

export interface SegmentedOption {
  value: string;
  label: string;
  disabled?: boolean;
}

export interface SegmentedControlProps {
  options: SegmentedOption[];
  value: string;
  onChange: (value: string) => void;
  className?: string;
  "aria-label"?: string;
}

/** 二到四项分段切换（docs/20 §2 SegmentedControl）：选中态高对比。 */
export function SegmentedControl({ options, value, onChange, className, ...rest }: SegmentedControlProps) {
  return (
    <div className={cn("inline-flex items-center gap-1 rounded-md border border-border bg-surface-2 p-0.5", className)} {...rest}>
      {options.map((opt) => (
        <button
          key={opt.value}
          type="button"
          aria-pressed={opt.value === value}
          disabled={opt.disabled}
          onClick={() => onChange(opt.value)}
          className={cn(
            "rounded-sm px-3 py-1 text-sm transition-colors disabled:pointer-events-none disabled:opacity-50",
            opt.value === value ? "bg-background text-foreground shadow-sm" : "text-secondary hover:text-foreground",
          )}
        >
          {opt.label}
        </button>
      ))}
    </div>
  );
}
