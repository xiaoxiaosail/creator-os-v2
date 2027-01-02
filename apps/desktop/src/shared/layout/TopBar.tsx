import { Link } from "react-router-dom";
import { Activity, Bell, PanelRight, Plus, Search } from "lucide-react";
import { cn } from "../lib/cn";

interface TopBarProps {
  panelOpen: boolean;
  onTogglePanel: () => void;
  /** 打开命令面板（Ctrl+K 接通；命令列表由 AppShell 提供）。 */
  onOpenPalette: () => void;
  /** 打开通知中心抽屉（docs/18 §2.3）。 */
  onOpenNotifications?: () => void;
  /** 未读通知数；来自 bootstrap 摘要，0 或缺省时不展示角标。 */
  unreadCount?: number;
}

/**
 * 顶部栏（docs/03 §2.2、docs/18 §2.3）：Logo、全局搜索入口、快捷创建、通知、
 * 上下文面板开关、设置与用户菜单占位。
 */
export function TopBar({ panelOpen, onTogglePanel, onOpenPalette, onOpenNotifications, unreadCount = 0 }: TopBarProps) {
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
          aria-label={unreadCount > 0 ? `通知中心，${unreadCount} 条未读` : "通知中心"}
          title="通知中心"
          onClick={onOpenNotifications}
          className="relative flex h-9 w-9 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
        >
          <Bell className="h-5 w-5" aria-hidden="true" />
          {unreadCount > 0 ? (
            <span className="absolute -right-0.5 -top-0.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-danger px-1 text-[10px] font-medium text-primary-foreground">
              {unreadCount > 99 ? "99+" : unreadCount}
            </span>
          ) : null}
        </button>
        <button
          type="button"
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
