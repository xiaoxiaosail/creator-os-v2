import { useState } from "react";
import { Outlet, matchPath, useLocation, useNavigate } from "react-router-dom";
import {
  useCreatorEventsBootstrap,
  useMediaQuery,
  BREAKPOINT_NARROW,
  BREAKPOINT_BELOW_SIDEBAR,
} from "../hooks";
import { SHORTCUT_COMBOS, useShortcutRegistry, type ShortcutAction } from "../shortcuts";
import { CommandPalette, type CommandGroup } from "../ui/command-palette/CommandPalette";
import { NotificationPanel } from "../notifications";
import { AppErrorBoundary } from "../../app/error-boundary";
import { RestartRequiredBanner, useBootstrap } from "../../app/bootstrap";
import { NAV_ITEMS } from "../../app/navigation";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";
import { ContextPanel } from "./ContextPanel";
import { StatusBar } from "./StatusBar";

/**
 * AppShell 三层布局（docs/03 第二章、docs/18 §1.3/§2.1）：
 * 顶部栏 56px ｜ 左侧导航 220/64px ｜ 主工作区（独立滚动）｜ 右侧上下文面板 300–360px ｜ 底部状态栏 28px。
 *
 * 响应式（docs/19 §9.2）：
 * - ≥1366px：完整三栏；
 * - 1280–1365px：右侧面板默认收起，展开时为右侧浮层；
 * - <1280px：左侧导航自动折叠为图标模式，右侧面板不占位。
 *
 * 本卡接入：单一事件源挂载（M0-N-04）、快捷键注册表（M0-F-05）、命令面板 Ctrl+K 接通。
 * 布局内状态持久化、真实数据加载由后续任务接入。
 */
export function AppShell() {
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  // 窄宽度（1280–1365px）首次进入时面板默认收起；宽屏默认展开。
  const [panelOpen, setPanelOpen] = useState<boolean>(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return true;
    return !window.matchMedia(BREAKPOINT_NARROW).matches;
  });
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [notificationsOpen, setNotificationsOpen] = useState(false);
  const navigate = useNavigate();
  const location = useLocation();
  const { payload: bootstrapPayload } = useBootstrap();

  const narrow = useMediaQuery(BREAKPOINT_NARROW);
  const belowSidebar = useMediaQuery(BREAKPOINT_BELOW_SIDEBAR);

  // 项目工作台路由自带阶段上下文面板（W4-06）；框架内不再渲染应用级全局面板，避免右侧双面板。
  const inWorkspace = matchPath("/projects/:projectId/*", location.pathname) !== null;

  // 应用级：挂载单一 Tauri 事件源到事件总线（StrictMode 安全，卸载即退订）。
  useCreatorEventsBootstrap();

  const sidebarEffectiveCollapsed = sidebarCollapsed || belowSidebar;
  const panelVisible = !inWorkspace && panelOpen && !belowSidebar;

  const paletteGroups: CommandGroup[] = [
    {
      id: "navigation",
      label: "导航",
      items: NAV_ITEMS.map((item) => ({
        id: `nav-${item.id}`,
        label: item.label,
        hint: item.path,
        icon: item.icon,
        onSelect: () => navigate(item.path),
      })),
    },
  ];

  const actions: ShortcutAction[] = [
    {
      id: "command.palette",
      combo: SHORTCUT_COMBOS.commandPalette,
      scope: "global",
      label: "打开 / 关闭命令面板",
      handler: () => setPaletteOpen((open) => !open),
    },
    {
      id: "project.new",
      combo: SHORTCUT_COMBOS.newProject,
      scope: "global",
      label: "新建内容项目",
      handler: () => navigate("/projects/new"),
    },
    // 保存 / 撤销 / 重做 / 提交：M0 暂无对应编辑与表单目标，先占位注册，
    // 具体动作由编辑器 / 表单页面接入（见 feedback/W4-02.md 遗留清单）。
    { id: "doc.save", combo: SHORTCUT_COMBOS.save, scope: "global", label: "保存", handler: () => undefined },
    { id: "doc.undo", combo: SHORTCUT_COMBOS.undo, scope: "editor", label: "撤销", handler: () => undefined },
    { id: "doc.redo", combo: SHORTCUT_COMBOS.redo, scope: "editor", label: "重做", handler: () => undefined },
    { id: "form.submit", combo: SHORTCUT_COMBOS.submit, scope: "global", label: "提交", handler: () => undefined },
  ];
  useShortcutRegistry(actions);

  return (
    <div className="flex h-screen flex-col bg-background text-foreground">
      <TopBar
        panelOpen={panelVisible}
        onTogglePanel={() => setPanelOpen((open) => !open)}
        onOpenPalette={() => setPaletteOpen(true)}
        onOpenNotifications={() => setNotificationsOpen(true)}
        unreadCount={bootstrapPayload?.unread_notification_count ?? 0}
      />
      <div className="relative flex flex-1 overflow-hidden">
        <Sidebar collapsed={sidebarEffectiveCollapsed} onToggle={() => setSidebarCollapsed((v) => !v)} />
        <main className="flex-1 overflow-y-auto">
          <RestartRequiredBanner />
          <AppErrorBoundary level="route">
            <Outlet />
          </AppErrorBoundary>
        </main>
        {panelVisible ? <ContextPanel overlay={narrow} onClose={() => setPanelOpen(false)} /> : null}
      </div>
      <StatusBar />
      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} groups={paletteGroups} />
      {notificationsOpen ? (
        <NotificationPanel open={notificationsOpen} onClose={() => setNotificationsOpen(false)} />
      ) : null}
    </div>
  );
}
