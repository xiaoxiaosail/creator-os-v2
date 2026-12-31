import { cn } from "../../lib/cn";

export interface TabItem {
  id: string;
  label: string;
  disabled?: boolean;
}

export interface TabsProps {
  items: TabItem[];
  value: string;
  onChange: (id: string) => void;
  className?: string;
  "aria-label"?: string;
}

/** 页面内页签（docs/20 §2 Tabs）；与路由 query 同步的封装由业务层 RouteTabs 接入。 */
export function Tabs({ items, value, onChange, className, ...rest }: TabsProps) {
  return (
    <div role="tablist" className={cn("flex gap-1 overflow-x-auto border-b border-border", className)} {...rest}>
      {items.map((item) => (
        <button
          key={item.id}
          type="button"
          role="tab"
          aria-selected={item.id === value}
          disabled={item.disabled}
          onClick={() => onChange(item.id)}
          className={cn(
            "-mb-px whitespace-nowrap border-b-2 px-3 py-2 text-sm transition-colors disabled:pointer-events-none disabled:opacity-50",
            item.id === value
              ? "border-primary text-primary"
              : "border-transparent text-secondary hover:text-foreground",
          )}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}
