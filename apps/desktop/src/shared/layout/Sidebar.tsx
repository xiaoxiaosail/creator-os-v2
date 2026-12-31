import { NavLink } from "react-router-dom";
import { ChevronLeft, ChevronRight, Palette } from "lucide-react";
import { NAV_ITEMS } from "../../app/navigation";
import { cn } from "../lib/cn";

interface SidebarProps {
  collapsed: boolean;
  onToggle: () => void;
}

/**
 * 左侧一级导航（docs/03 §2.3、docs/18 §2.1）：默认 220px，可折叠至 64px 图标模式；
 * 当前路由高亮。折叠状态持久化由后续任务接入。
 */
export function Sidebar({ collapsed, onToggle }: SidebarProps) {
  return (
    <nav
      className={cn(
        "flex flex-col border-r border-border bg-surface transition-[width]",
        collapsed ? "w-sidebar-collapsed" : "w-sidebar",
      )}
      aria-label="一级导航"
    >
      <ul className="flex-1 space-y-1 overflow-y-auto p-2">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          return (
            <li key={item.id}>
              <NavLink
                to={item.path}
                end={item.path === "/"}
                title={collapsed ? item.label : undefined}
                className={({ isActive }) =>
                  cn(
                    "flex items-center gap-3 rounded-md px-3 py-2 text-sm",
                    isActive ? "bg-primary-soft text-primary" : "text-secondary hover:bg-surface-2",
                    collapsed && "justify-center px-2",
                  )
                }
              >
                <Icon className="h-5 w-5 shrink-0" aria-hidden="true" />
                {!collapsed ? <span className="truncate">{item.label}</span> : null}
              </NavLink>
            </li>
          );
        })}
      </ul>

      <div className="space-y-1 border-t border-border p-2">
        <NavLink
          to="/design-system"
          title="设计令牌"
          className={({ isActive }) =>
            cn(
              "flex items-center gap-3 rounded-md px-3 py-2 text-sm",
              isActive ? "bg-primary-soft text-primary" : "text-secondary hover:bg-surface-2",
              collapsed && "justify-center px-2",
            )
          }
        >
          <Palette className="h-5 w-5 shrink-0" aria-hidden="true" />
          {!collapsed ? <span className="truncate">设计令牌</span> : null}
        </NavLink>
        <button
          type="button"
          onClick={onToggle}
          aria-label={collapsed ? "展开导航" : "折叠导航"}
          className={cn(
            "flex w-full items-center gap-3 rounded-md px-3 py-2 text-sm text-secondary hover:bg-surface-2",
            collapsed && "justify-center px-2",
          )}
        >
          {collapsed ? (
            <ChevronRight className="h-5 w-5 shrink-0" aria-hidden="true" />
          ) : (
            <ChevronLeft className="h-5 w-5 shrink-0" aria-hidden="true" />
          )}
          {!collapsed ? <span>折叠导航</span> : null}
        </button>
      </div>
    </nav>
  );
}
