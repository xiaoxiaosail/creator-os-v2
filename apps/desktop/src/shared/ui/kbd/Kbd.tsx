import { cn } from "../../lib/cn";

export interface KbdProps {
  /** 快捷键按键，如 ["Ctrl", "K"]；单个按键传字符串即可。 */
  keys: string | string[];
  className?: string;
}

/** 快捷键按键提示（docs/20 §2 Kbd、docs/05 §11.4：菜单项 / 命令需展示快捷键）。 */
export function Kbd({ keys, className }: KbdProps) {
  const items = Array.isArray(keys) ? keys : [keys];
  return (
    <span className={cn("inline-flex items-center gap-1", className)}>
      {items.map((key) => (
        <kbd
          key={key}
          className="rounded-sm border border-border bg-surface-2 px-1.5 py-0.5 font-mono text-xs text-secondary"
        >
          {key}
        </kbd>
      ))}
    </span>
  );
}
