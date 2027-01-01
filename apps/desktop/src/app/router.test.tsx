import { render, screen, within } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { ToastProvider } from "../shared/ui";
import { NAV_ITEMS } from "./navigation";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";
const PROJECT_ID = "123e4567-e89b-42d3-a567-426614174000";

function makeProject() {
  return {
    id: PROJECT_ID,
    project_code: "PJ-001",
    project_name: "测试项目",
    creator_account_id: "a-1",
    platform_id: "pl-1",
    description: null,
    content_type: "短视频",
    primary_goal: null,
    target_audience: null,
    project_status: "scripting",
    current_stage: "script",
    planned_publish_at: null,
    actual_publish_at: null,
    revision: 1,
    created_at: NOW,
    updated_at: NOW,
    archived_at: null,
  };
}

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation((cmd: string) => {
    if (cmd === "project_get") return Promise.resolve(makeProject());
    if (cmd === "account_get") {
      return Promise.resolve({ id: "a-1", name: "账号甲", platform_id: "pl-1", status: "active" });
    }
    if (cmd === "platform_list") return Promise.resolve([{ id: "pl-1", platform_name: "抖音" }]);
    return Promise.resolve({ items: [], total: 0, page: 1, page_size: 20 });
  });
});

function renderAt(path: string) {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={[path]}>
          <App />
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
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

  it("/projects/:projectId 重定向到概览阶段", async () => {
    renderAt("/projects/123e4567-e89b-42d3-a567-426614174000");
    expect(await screen.findByRole("heading", { name: "概览" })).toBeTruthy();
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

  it("无权限预留页 /403 可访问（docs/18 §5）", () => {
    renderAt("/403");
    expect(screen.getByRole("heading", { name: /无权限访问/ })).toBeTruthy();
  });

  it("`/scripts` 别名重定向到 `/script` 文案阶段（docs/18 §3.1）", async () => {
    renderAt("/projects/123e4567-e89b-42d3-a567-426614174000/scripts");
    expect(await screen.findByRole("heading", { name: "文案" })).toBeTruthy();
  });
});
