import { Link } from "react-router-dom";
import { Activity, Bell, PanelRight, Plus, Search } from "lucide-react";
import { cn } from "../lib/cn";

interface TopBarProps {
  panelOpen: boolean;
  onTogglePanel: () => void;
  /** 打开命令面板（Ctrl+K 接通；命令列表由 AppShell 提供）。 */
  onOpenPalette: () => void;
}

/**
 * 顶部栏（docs/03 §2.2、docs/18 §2.3）：Logo、全局搜索入口、快捷创建、通知、
 * 上下文面板开关、设置与用户菜单占位。命令中心 / 通知抽屉由后续任务接入。
 */
export function TopBar({ panelOpen, onTogglePanel, onOpenPalette }: TopBarProps) {
  return (
    <header className="flex h-[var(--layout-topbar-height)] items-center gap-3 border-b border-border bg-background px-4">
      <Link to="/" className="flex items-center gap-2 font-semibold text-foreground">
        <span className="flex h-7 w-7 items-center justify-center rounded-md bg-primary-soft text-primary">
          <Activity className="h-4 w-4" aria-hidden="true" />
        </span>
        Creator OS
      </Link>

      <button
        type="button"
        aria-label="全局搜索（Ctrl+K）"
        title="打开命令面板（Ctrl+K）"
        onClick={onOpenPalette}
        className="ml-4 flex w-64 items-center gap-2 rounded-md border border-border bg-surface px-3 py-1.5 text-sm text-muted-foreground hover:bg-surface-2"
      >
        <Search className="h-4 w-4" aria-hidden="true" />
        <span className="flex-1 text-left">搜索项目、选题、素材…</span>
        <kbd className="rounded-sm border border-border px-1 text-xs">Ctrl+K</kbd>
      </button>

      <div className="ml-auto flex items-center gap-1">
        <button
          type="button"
          aria-label="快捷创建"
          title="快捷创建（骨架占位，由后续任务接入）"
          className="flex h-9 w-9 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
        >
          <Plus className="h-5 w-5" aria-hidden="true" />
        </button>
        <button
          type="button"
          aria-label="通知"
          title="通知中心（骨架占位，由后续任务接入）"
          className="flex h-9 w-9 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
        >
          <Bell className="h-5 w-5" aria-hidden="true" />
        </button>
        <button
          onClick={onTogglePanel}
          aria-label={panelOpen ? "关闭上下文面板" : "打开上下文面板"}
          aria-pressed={panelOpen}
          title="上下文面板开关"
          className={cn(
            "flex h-9 w-9 items-center justify-center rounded-md hover:bg-surface-2",
            panelOpen ? "text-primary" : "text-secondary",
          )}
        >
          <PanelRight className="h-5 w-5" aria-hidden="true" />
        </button>
        <Link
          to="/settings"
          aria-label="系统设置"
          title="系统设置"
          className="flex h-9 w-9 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
        >
          <span className="flex h-6 w-6 items-center justify-center rounded-full bg-surface-2 text-xs">
            用户
          </span>
        </Link>
      </div>
    </header>
  );
}
