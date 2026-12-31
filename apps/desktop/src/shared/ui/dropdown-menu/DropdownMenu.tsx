import { useState, type ReactElement } from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "../../lib/cn";
import { Popover } from "../popover/Popover";
import { Kbd } from "../kbd/Kbd";

export interface DropdownMenuItem {
  id: string;
  label: string;
  icon?: LucideIcon;
  danger?: boolean;
  disabled?: boolean;
  hint?: string;
  onSelect?: () => void;
}

export interface DropdownMenuGroup {
  label?: string;
  items: DropdownMenuItem[];
}

export interface DropdownMenuProps {
  trigger: ReactElement;
  groups: DropdownMenuGroup[];
  align?: "start" | "end";
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}

/** 下拉菜单（docs/20 §2 Popover / DropdownMenu、docs/05 §3.3）：危险项置底并分隔；不可用项保留并标注原因。 */
export function DropdownMenu({ trigger, groups, align = "end", open, onOpenChange }: DropdownMenuProps) {
  const [internalOpen, setInternalOpen] = useState(false);
  const shown = open ?? internalOpen;

  const setShown = (next: boolean) => {
    setInternalOpen(next);
    onOpenChange?.(next);
  };

  const renderItem = (item: DropdownMenuItem) => {
    const Icon = item.icon;
    return (
      <button
        key={item.id}
        type="button"
        role="menuitem"
        disabled={item.disabled}
        onClick={() => {
          if (item.disabled) return;
          setShown(false);
          item.onSelect?.();
        }}
        className={cn(
          "flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-sm disabled:pointer-events-none disabled:opacity-50",
          item.danger ? "text-danger hover:bg-danger/10" : "text-foreground hover:bg-surface-2",
        )}
      >
        {Icon ? <Icon className="h-4 w-4 shrink-0" aria-hidden="true" /> : null}
        <span className="flex-1 truncate">{item.label}</span>
        {item.hint ? <Kbd keys={item.hint} /> : null}
      </button>
    );
  };

  return (
    <Popover
      trigger={trigger}
      open={shown}
      onOpenChange={setShown}
      align={align}
      content={
        <div className="min-w-[180px] p-1">
          {groups.map((group, groupIndex) => {
            const safeItems = group.items ?? [];
            const normal = safeItems.filter((item) => !item.danger);
            const danger = safeItems.filter((item) => item.danger);
            return (
              <div key={group.label ?? `group-${groupIndex}`}>
                {group.label ? <p className="px-2.5 pt-1.5 text-xs text-muted-foreground">{group.label}</p> : null}
                {normal.map(renderItem)}
                {danger.length > 0 ? (
                  <>
                    <div className="my-1 border-t border-border" aria-hidden="true" />
                    {danger.map(renderItem)}
                  </>
                ) : null}
              </div>
            );
          })}
        </div>
      }
    />
  );
}
