import { render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it } from "vitest";
import App from "../App";
import { NAV_ITEMS } from "./navigation";

function renderAt(path: string) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  );
}

describe("AppShell 一级导航", () => {
  it("侧边栏渲染 14 个一级导航项", () => {
    renderAt("/");
    const nav = screen.getByLabelText("一级导航");
    const list = nav.querySelector("ul");
    expect(list).not.toBeNull();
    expect(within(list as HTMLElement).getAllByRole("link")).toHaveLength(NAV_ITEMS.length);
  });

  it.each(NAV_ITEMS)("路由 $path 渲染页面标题：$title", ({ path, title }) => {
    renderAt(path);
    expect(screen.getByRole("heading", { name: title })).toBeTruthy();
  });

  it("当前路由导航项高亮（aria-current=page）", () => {
    renderAt("/projects");
    const nav = screen.getByLabelText("一级导航");
    const activeLink = within(nav).getByRole("link", { name: "内容项目" });
    expect(activeLink.getAttribute("aria-current")).toBe("page");
  });

  it("非当前路由导航项不标记高亮", () => {
    renderAt("/projects");
    const nav = screen.getByLabelText("一级导航");
    const otherLink = within(nav).getByRole("link", { name: "工作台" });
    expect(otherLink.getAttribute("aria-current")).toBeNull();
  });
});

describe("HashRouter 路由骨架", () => {
  it("未知路由渲染 404 页面", () => {
    renderAt("/no-such-route");
    expect(screen.getByRole("heading", { name: /页面不存在/ })).toBeTruthy();
  });

  it("/projects/:projectId 重定向到概览阶段", () => {
    renderAt("/projects/123e4567-e89b-42d3-a567-426614174000");
    expect(screen.getByRole("heading", { name: "概览" })).toBeTruthy();
  });

  it("系统管理子路由 /settings/about 渲染占位页", () => {
    renderAt("/settings/about");
    expect(screen.getByRole("heading", { name: "关于" })).toBeTruthy();
  });

  it("设计令牌展示页可访问", () => {
    renderAt("/design-system");
    expect(screen.getByRole("heading", { name: /设计令牌/ })).toBeTruthy();
  });

  it("启动状态页 /startup 可访问", () => {
    renderAt("/startup");
    expect(screen.getByRole("heading", { name: /正在启动/ })).toBeTruthy();
  });
});
