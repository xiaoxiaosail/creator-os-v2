import { useMemo, useState, type KeyboardEvent } from "react";
import { createPortal } from "react-dom";
import type { LucideIcon } from "lucide-react";
import { ChevronRight, Search } from "lucide-react";
import { cn } from "../../lib/cn";
import { useFocusTrap, useScrollLock } from "../internal/dom";

export interface CommandItem {
  id: string;
  label: string;
  hint?: string;
  icon?: LucideIcon;
  danger?: boolean;
  disabled?: boolean;
  /** 不可用原因（docs/20 §2：不可用项保留并标注原因）。 */
  reason?: string;
  onSelect?: () => void;
}

export interface CommandGroup {
  id: string;
  label: string;
  items: CommandItem[];
}

export interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  groups: CommandGroup[];
  placeholder?: string;
}

interface FlattenedItem {
  item: CommandItem;
  groupLabel: string;
}

/**
 * 命令面板（docs/20 §2 CommandPalette、docs/05 §5.1）：搜索 / 上下键 / Enter / Esc；
 * 打开焦点进入、关闭焦点回收；只做命令分发，不含业务跳转与 IPC。
 */
export function CommandPalette({ open, onClose, groups, placeholder = "输入命令或搜索…" }: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const panelRef = useFocusTrap<HTMLDivElement>({ active: open, onEscape: onClose });
  useScrollLock(open);

  const visibleGroups = useMemo(() => {
    const q = query.trim().toLowerCase();
    return groups
      .map((group) => ({
        ...group,
        items: group.items.filter((item) => !q || item.label.toLowerCase().includes(q)),
      }))
      .filter((group) => group.items.length > 0);
  }, [groups, query]);

  const visible = useMemo<FlattenedItem[]>(
    () => visibleGroups.flatMap((group) => group.items.map((item) => ({ item, groupLabel: group.label }))),
    [visibleGroups],
  );

  if (!open) return null;

  const select = (entry: FlattenedItem | undefined) => {
    if (!entry || entry.item.disabled) return;
    onClose();
    entry.item.onSelect?.();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActiveIndex((index) => Math.min(visible.length - 1, index + 1));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActiveIndex((index) => Math.max(0, index - 1));
    } else if (event.key === "Enter") {
      event.preventDefault();
      select(visible[activeIndex]);
    }
  };

  return createPortal(
    <div className="fixed inset-0 z-50 flex items-start justify-center p-4 pt-[12vh]">
      <div className="absolute inset-0 bg-foreground/30" aria-hidden="true" onClick={onClose} />
      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-label="命令面板"
        className="relative flex w-full max-w-xl flex-col overflow-hidden rounded-lg border border-border bg-surface shadow-overlay"
        onKeyDown={onKeyDown}
      >
        <div className="flex items-center gap-2 border-b border-border px-4">
          <Search className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
          <input
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActiveIndex(0);
            }}
            placeholder={placeholder}
            aria-label="命令搜索"
            className="h-11 w-full bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          />
        </div>
        <div role="listbox" aria-label="命令列表" className="max-h-80 overflow-y-auto p-1.5">
          {visibleGroups.length === 0 ? (
            <p className="px-3 py-6 text-center text-xs text-muted-foreground">无匹配命令</p>
          ) : (
            visibleGroups.map((group) => (
              <div key={group.id} role="group" aria-label={group.label}>
                <p className="px-3 pt-1.5 text-xs text-muted-foreground">{group.label}</p>
                {group.items.map((item) => {
                  const index = visible.findIndex((entry) => entry.item.id === item.id);
                  const Icon = item.icon;
                  const active = index === activeIndex;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      role="option"
                      aria-selected={active}
                      aria-disabled={item.disabled || undefined}
                      id={`command-item-${item.id}`}
                      onMouseEnter={() => setActiveIndex(index)}
                      onClick={() => select(visible[index])}
                      className={cn(
                        "flex w-full items-center gap-2.5 rounded-sm px-3 py-2 text-left",
                        active && "bg-surface-2",
                        item.disabled && "pointer-events-none opacity-50",
                      )}
                    >
                      {Icon ? <Icon className="h-4 w-4 shrink-0 text-muted-foreground" aria-hidden="true" /> : null}
                      <span className={cn("flex-1 text-sm", item.danger ? "text-danger" : "text-foreground")}>
                        {item.label}
                      </span>
                      {item.hint ? <ChevronRight className="h-3.5 w-3.5 text-muted-foreground" aria-hidden="true" /> : null}
                      {item.disabled && item.reason ? (
                        <span className="text-xs text-muted-foreground">{item.reason}</span>
                      ) : null}
                    </button>
                  );
                })}
              </div>
            ))
          )}
        </div>
      </div>
    </div>,
    document.body,
  );
}
