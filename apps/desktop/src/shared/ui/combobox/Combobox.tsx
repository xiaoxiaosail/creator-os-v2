import { useMemo, useRef, useState } from "react";
import { Check, ChevronDown, Plus, X } from "lucide-react";
import { cn } from "../../lib/cn";
import { useClickOutside } from "../internal/use-click-outside";

export interface ComboboxOption {
  value: string;
  label: string;
  disabled?: boolean;
}

export interface ComboboxProps {
  options: ComboboxOption[];
  multiple?: boolean;
  value: string[] | string | null;
  onChange: (value: string[] | string | null) => void;
  placeholder?: string;
  emptyText?: string;
  /** 允许根据输入创建新选项（docs/20 §2 Combobox）。 */
  onCreate?: (label: string) => void;
  disabled?: boolean;
  className?: string;
  "aria-label"?: string;
}

/** 可搜索组合框（docs/20 §2 Combobox）：单选 / 多选；远程检索由调用方注入 options。 */
export function Combobox({
  options,
  multiple = false,
  value,
  onChange,
  placeholder = "请选择",
  emptyText = "无匹配选项",
  onCreate,
  disabled = false,
  className,
  ...rest
}: ComboboxProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const wrapperRef = useRef<HTMLDivElement | null>(null);

  const close = () => {
    setOpen(false);
    setQuery("");
  };

  useClickOutside(wrapperRef, close, open);

  const selectedValues: string[] = multiple
    ? Array.isArray(value)
      ? value
      : []
    : typeof value === "string"
      ? [value]
      : [];

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return options;
    return options.filter((opt) => opt.label.toLowerCase().includes(q));
  }, [options, query]);

  const commitSingle = (next: string | null) => {
    onChange(next);
    close();
  };

  const toggleMulti = (next: string) => {
    const current = selectedValues;
    onChange(current.includes(next) ? current.filter((v) => v !== next) : [...current, next]);
  };

  const trimmed = query.trim();
  const canCreate = Boolean(onCreate) && trimmed.length > 0 && !options.some((opt) => opt.label === trimmed);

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
        className="flex min-h-9 w-full flex-wrap items-center gap-1.5 rounded-md border border-border bg-background px-2.5 py-1.5 text-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40 disabled:pointer-events-none disabled:opacity-50"
        {...rest}
      >
        {selectedValues.length === 0 ? (
          <span className="text-muted-foreground">{placeholder}</span>
        ) : multiple ? (
          selectedValues.map((v) => {
            const opt = options.find((o) => o.value === v);
            return (
              <span key={v} className="inline-flex items-center gap-1 rounded-sm bg-surface-2 px-1.5 py-0.5 text-xs text-foreground">
                {opt?.label ?? v}
                <span
                  role="button"
                  aria-label="移除选项"
                  onClick={(event) => {
                    event.stopPropagation();
                    toggleMulti(v);
                  }}
                  className="inline-flex"
                >
                  <X className="h-3 w-3" />
                </span>
              </span>
            );
          })
        ) : (
          <span className="truncate text-foreground">{options.find((o) => o.value === selectedValues[0])?.label ?? selectedValues[0]}</span>
        )}
        <ChevronDown className={cn("ml-auto h-4 w-4 text-muted-foreground transition-transform", open && "rotate-180")} aria-hidden="true" />
      </button>

      {open ? (
        <div className="absolute z-40 mt-1 w-full min-w-[180px] rounded-md border border-border bg-surface shadow-overlay">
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
          <div role="listbox" className="max-h-56 overflow-y-auto p-1">
            {filtered.length === 0 && !canCreate ? (
              <p className="px-2 py-3 text-center text-xs text-muted-foreground">{emptyText}</p>
            ) : (
              filtered.map((opt) => {
                const selected = selectedValues.includes(opt.value);
                return (
                  <button
                    key={opt.value}
                    type="button"
                    role="option"
                    aria-selected={selected}
                    disabled={opt.disabled}
                    onClick={() => (multiple ? toggleMulti(opt.value) : commitSingle(opt.value))}
                    className={cn(
                      "flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-sm disabled:pointer-events-none disabled:opacity-50",
                      selected ? "bg-primary-soft text-primary" : "text-foreground hover:bg-surface-2",
                    )}
                  >
                    <span className="flex-1 truncate">{opt.label}</span>
                    {selected ? <Check className="h-4 w-4" aria-hidden="true" /> : null}
                  </button>
                );
              })
            )}
            {canCreate ? (
              <button
                type="button"
                onClick={() => {
                  onCreate?.(trimmed);
                  close();
                }}
                className="flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-sm text-primary hover:bg-surface-2"
              >
                <Plus className="h-4 w-4" aria-hidden="true" />
                创建「{trimmed}」
              </button>
            ) : null}
          </div>
        </div>
      ) : null}
    </div>
  );
}
