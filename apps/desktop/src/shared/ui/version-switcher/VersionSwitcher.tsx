import { useState } from "react";
import { Check, ChevronDown } from "lucide-react";
import { cn } from "../../lib/cn";
import { Popover } from "../popover/Popover";
import { StatusBadge } from "../status-badge/StatusBadge";
import { TimeText } from "../time-text/TimeText";

export interface VersionItem {
  id: string;
  label: string;
  createdAt?: string;
  authorSource?: string;
  status?: string;
  isCurrent?: boolean;
}

export interface VersionSwitcherProps {
  versions: VersionItem[];
  value: string | null;
  onSelect: (id: string) => void;
  disabled?: boolean;
  className?: string;
}

/** 版本下拉（docs/20 §3.1 VersionSwitcher）：当前 / 历史 / 草稿只读切换，不直接修改历史版本。 */
export function VersionSwitcher({ versions, value, onSelect, disabled = false, className }: VersionSwitcherProps) {
  const [open, setOpen] = useState(false);
  const current = versions.find((item) => item.id === value) ?? null;

  return (
    <Popover
      trigger={
        <button
          type="button"
          disabled={disabled}
          aria-haspopup="listbox"
          aria-expanded={open}
          className={cn(
            "flex h-9 items-center gap-2 rounded-md border border-border bg-background px-3 text-sm text-foreground disabled:pointer-events-none disabled:opacity-50",
            className,
          )}
        >
          <span className="max-w-[160px] truncate">{current?.label ?? "选择版本"}</span>
          <ChevronDown className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
        </button>
      }
      open={open}
      onOpenChange={setOpen}
      align="start"
      content={
        <ul role="listbox" className="max-h-64 w-72 overflow-y-auto p-1">
          {versions.map((version) => (
            <li key={version.id}>
              <button
                type="button"
                role="option"
                aria-selected={version.id === value}
                onClick={() => {
                  onSelect(version.id);
                  setOpen(false);
                }}
                className="flex w-full items-start gap-2 rounded-sm px-2.5 py-2 text-left hover:bg-surface-2"
              >
                <span className="flex-1">
                  <span className="flex items-center gap-2">
                    <span className="text-sm text-foreground">{version.label}</span>
                    {version.status ? <StatusBadge status={version.status} /> : null}
                  </span>
                  <span className="mt-0.5 flex items-center gap-2 text-xs text-muted-foreground">
                    {version.createdAt ? <TimeText date={version.createdAt} absolute /> : null}
                    {version.authorSource ? <span>来源：{version.authorSource}</span> : null}
                  </span>
                </span>
                {version.isCurrent || version.id === value ? (
                  <Check className="mt-1 h-4 w-4 text-primary" aria-hidden="true" />
                ) : null}
              </button>
            </li>
          ))}
        </ul>
      }
    />
  );
}
