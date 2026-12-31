import { useState } from "react";
import { Outlet } from "react-router-dom";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";
import { ContextPanel } from "./ContextPanel";
import { StatusBar } from "./StatusBar";

/**
 * AppShell 三层布局（docs/03 第二章、docs/18 §1.3/§2.1）：
 * 顶部栏 56px ｜ 左侧导航 220/64px ｜ 主工作区（独立滚动）｜ 右侧上下文面板 300–360px ｜ 底部状态栏 28px。
 * 全部一级页面默认使用本布局；布局内状态持久化由后续任务接入。
 */
export function AppShell() {
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [panelOpen, setPanelOpen] = useState(true);

  return (
    <div className="flex h-screen flex-col bg-background text-foreground">
      <TopBar panelOpen={panelOpen} onTogglePanel={() => setPanelOpen((open) => !open)} />
      <div className="flex flex-1 overflow-hidden">
        <Sidebar collapsed={sidebarCollapsed} onToggle={() => setSidebarCollapsed((v) => !v)} />
        <main className="flex-1 overflow-y-auto">
          <Outlet />
        </main>
        {panelOpen ? <ContextPanel onClose={() => setPanelOpen(false)} /> : null}
      </div>
      <StatusBar />
    </div>
  );
}
