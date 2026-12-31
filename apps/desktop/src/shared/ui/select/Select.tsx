import { useMemo, useRef, useState } from "react";
import { Check, ChevronDown, Loader2, X } from "lucide-react";
import { cn } from "../../lib/cn";
import { useClickOutside } from "../internal/use-click-outside";

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean;
  group?: string;
}

export interface SelectProps {
  options: SelectOption[];
  value: string | null;
  onChange: (value: string | null) => void;
  placeholder?: string;
  clearable?: boolean;
  searchable?: boolean;
  loading?: boolean;
  emptyText?: string;
  error?: boolean;
  disabled?: boolean;
  className?: string;
  "aria-label"?: string;
}

/** 下拉单选（docs/20 §2 Select）：支持分组、清除、内置加载与空选项文案；远程数据由调用方注入。 */
export function Select({
  options,
  value,
  onChange,
  placeholder = "请选择",
  clearable = false,
  searchable = false,
  loading = false,
  emptyText = "暂无选项",
  error = false,
  disabled = false,
  className,
  ...rest
}: SelectProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const wrapperRef = useRef<HTMLDivElement | null>(null);

  const close = () => {
    setOpen(false);
    setQuery("");
  };

  useClickOutside(wrapperRef, close, open);

  const selected = options.find((opt) => opt.value === value) ?? null;

  const filtered = useMemo(() => {
    if (!searchable || !query.trim()) return options;
    const q = query.trim().toLowerCase();
    return options.filter((opt) => opt.label.toLowerCase().includes(q));
  }, [options, query, searchable]);

  const groups = useMemo(() => {
    const map = new Map<string, SelectOption[]>();
    for (const opt of filtered) {
      const key = opt.group ?? "";
      const list = map.get(key) ?? [];
      list.push(opt);
      map.set(key, list);
    }
    return Array.from(map.entries());
  }, [filtered]);

  const commit = (next: string | null) => {
    onChange(next);
    close();
  };

  return (
    <div
      ref={wrapperRef}
      className={cn("relative", className)}
      onKeyDown={(event) => {
        if (event.key === "Escape") close();
      }}
    >
      <button
        type="button"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => (open ? close() : setOpen(true))}
        className={cn(
          "flex h-9 w-full items-center gap-2 rounded-md border bg-background px-3 text-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40 disabled:pointer-events-none disabled:opacity-50",
          error ? "border-danger" : "border-border",
        )}
        {...rest}
      >
        <span className={cn("flex-1 truncate text-left", selected ? "text-foreground" : "text-muted-foreground")}>
          {selected ? selected.label : placeholder}
        </span>
        {loading ? (
          <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" aria-hidden="true" />
        ) : clearable && value ? (
          <span
            aria-hidden="true"
            onClick={(event) => {
              event.stopPropagation();
              onChange(null);
            }}
            className="inline-flex text-muted-foreground hover:text-foreground"
          >
            <X className="h-4 w-4" />
          </span>
        ) : (
          <ChevronDown className={cn("h-4 w-4 text-muted-foreground transition-transform", open && "rotate-180")} aria-hidden="true" />
        )}
      </button>

      {open ? (
        <div className="absolute z-40 mt-1 w-full min-w-[160px] rounded-md border border-border bg-surface shadow-overlay">
          {searchable ? (
            <div className="border-b border-border p-2">
              <input
                autoFocus
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="搜索选项"
                aria-label="搜索选项"
                className="w-full bg-transparent px-1 text-sm outline-none placeholder:text-muted-foreground"
              />
            </div>
          ) : null}
          <div role="listbox" className="max-h-56 overflow-y-auto p-1">
            {groups.length === 0 ? (
              <p className="px-2 py-3 text-center text-xs text-muted-foreground">{emptyText}</p>
            ) : (
              groups.map(([group, groupOptions]) => (
                <div key={group || "__default"}>
                  {group ? <p className="px-2 pt-1.5 text-xs text-muted-foreground">{group}</p> : null}
                  {groupOptions.map((opt) => (
                    <button
                      key={opt.value}
                      type="button"
                      role="option"
                      aria-selected={opt.value === value}
                      disabled={opt.disabled}
                      onClick={() => commit(opt.value)}
                      className={cn(
                        "flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left text-sm disabled:pointer-events-none disabled:opacity-50",
                        opt.value === value ? "bg-primary-soft text-primary" : "text-foreground hover:bg-surface-2",
                      )}
                    >
                      <span className="flex-1 truncate">{opt.label}</span>
                      {opt.value === value ? <Check className="h-4 w-4" aria-hidden="true" /> : null}
                    </button>
                  ))}
                </div>
              ))
            )}
          </div>
        </div>
      ) : null}
    </div>
  );
}
