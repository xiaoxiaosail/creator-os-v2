import { NavLink, Outlet } from "react-router-dom";
import {
  Bot,
  CloudCog,
  Database,
  DatabaseBackup,
  HardDrive,
  HeartPulse,
  Info,
  ScrollText,
  Settings,
  ShieldCheck,
  type LucideIcon,
} from "lucide-react";
import { cn } from "../../shared/lib/cn";

interface SettingsNavEntry {
  to: string;
  label: string;
  icon: LucideIcon;
  end?: boolean;
}

/** 系统管理二级导航（docs/18 §1.3 SettingsLayout、docs/19 第八章）。 */
const NAV_ENTRIES: readonly SettingsNavEntry[] = [
  { to: "/settings", label: "基础设置", icon: Settings, end: true },
  { to: "/settings/storage", label: "存储与 NAS", icon: HardDrive },
  { to: "/settings/database", label: "数据库", icon: Database },
  { to: "/settings/backups", label: "备份与恢复", icon: DatabaseBackup },
  { to: "/settings/mcp", label: "MCP", icon: Bot },
  { to: "/settings/ai", label: "AI 服务商", icon: CloudCog },
  { to: "/settings/logs", label: "系统日志", icon: ScrollText },
  { to: "/settings/audit", label: "操作审计", icon: ShieldCheck },
  { to: "/settings/health", label: "系统健康", icon: HeartPulse },
  { to: "/settings/about", label: "关于", icon: Info },
];

/**
 * 系统管理布局：左侧二级导航 + 右侧内容区（Outlet）。
 * 导航高亮当前路由；内容区独立滚动，不改变 AppShell 顶层框架。
 */
export function SettingsLayout() {
  return (
    <div className="flex h-full gap-4 p-4">
      <nav aria-label="系统管理二级导航" className="w-44 shrink-0">
        <h1 className="px-2 pb-3 text-lg font-medium text-foreground">系统管理</h1>
        <ul className="space-y-1">
          {NAV_ENTRIES.map(({ to, label, icon: Icon, end }) => (
            <li key={to}>
              <NavLink
                to={to}
                end={end}
                className={({ isActive }) =>
                  cn(
                    "flex items-center gap-3 rounded-md px-3 py-2 text-sm",
                    isActive ? "bg-primary-soft text-primary" : "text-secondary hover:bg-surface-2",
                  )
                }
              >
                <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
                <span className="truncate">{label}</span>
              </NavLink>
            </li>
          ))}
        </ul>
      </nav>
      <main className="min-w-0 flex-1 overflow-y-auto">
        <Outlet />
      </main>
    </div>
  );
}
