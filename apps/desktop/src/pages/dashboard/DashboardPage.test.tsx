import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi, beforeEach } from "vitest";
import { DashboardPage } from "./DashboardPage";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";

function emptyPage<T>(): { items: T[]; total: number; page: number; page_size: number } {
  return { items: [], total: 0, page: 1, page_size: 50 };
}

function bootstrapPayload() {
  return {
    app_version: "0.1.0",
    database: {
      engine: "sqlite",
      reachable: true,
      schema_version: 3,
      migration_count: 3,
      failed_migrations: 0,
    },
    unread_notification_count: 1,
    background_checks_deferred: true,
  };
}

function makeProject() {
  return {
    id: "p-1",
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

function makeAccount() {
  return {
    id: "a-1",
    name: "账号甲",
    platform_id: "pl-1",
    account_identifier: null,
    account_type: null,
    homepage_url: null,
    positioning: null,
    content_direction: null,
    target_audience: null,
    content_style: null,
    operation_goal: null,
    business_goal: null,
    update_frequency: null,
    description: null,
    note: null,
    status: "active",
    revision: 1,
    created_at: NOW,
    updated_at: NOW,
  };
}

function makeNotification() {
  return {
    id: "n-1",
    notification_type: "task_completed",
    title: "任务完成",
    body: "脚本初稿已生成，等待查看",
    related_object_type: "project",
    related_object_id: "p-1",
    read_at: null,
    created_at: NOW,
  };
}

function mockInvoke(impl: (cmd: string) => unknown) {
  invokeMock.mockImplementation((cmd: string) => Promise.resolve(impl(cmd)));
}

function renderDashboard() {
  // 测试环境关闭自动重试，便于直接断言失败态（生产重试约定见 query-client.ts）。
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={["/"]}>
        <DashboardPage />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("DashboardPage 工作台（W4-04）", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("空库：各分区展示引导空状态，不渲染假数据", async () => {
    mockInvoke((cmd) => {
      if (cmd === "app_bootstrap") return bootstrapPayload();
      return emptyPage();
    });

    renderDashboard();

    expect(await screen.findByRole("heading", { name: "工作台" })).toBeTruthy();
    expect(await screen.findByText("暂无待处理事项")).toBeTruthy();
    expect(await screen.findByText("还没有内容项目")).toBeTruthy();
    expect(await screen.findByText("暂无创作进度")).toBeTruthy();
    expect(screen.getByText("表现数据尚未接入")).toBeTruthy();
    expect(screen.getByText("暂无研究与 AI 任务")).toBeTruthy();
    // 系统状态来自真实 bootstrap，不展示假的在线子系统。
    expect(screen.getByText(/sqlite/)).toBeTruthy();
    expect(screen.getAllByText(/未接入/).length).toBeGreaterThan(0);
  });

  it("有数据：项目卡片与通知跳转正确，进度统计与系统状态展示真实数据", async () => {
    mockInvoke((cmd) => {
      switch (cmd) {
        case "app_bootstrap":
          return bootstrapPayload();
        case "project_list":
          return { items: [makeProject()], total: 1, page: 1, page_size: 50 };
        case "account_list":
          return { items: [makeAccount()], total: 1, page: 1, page_size: 100 };
        case "notification_list":
          return { items: [makeNotification()], total: 1, page: 1, page_size: 6 };
        default:
          return emptyPage();
      }
    });

    renderDashboard();

    // 项目卡片
    const projectLink = await screen.findByRole("link", { name: /进入项目 测试项目/ });
    expect(projectLink.getAttribute("href")).toBe("/projects/p-1/overview");
    expect(await screen.findByText("账号甲")).toBeTruthy();
    expect(screen.getByText("类型：短视频")).toBeTruthy();

    // 通知跳转到关联项目
    const notificationLink = await screen.findByRole("link", { name: /任务完成/ });
    expect(notificationLink.getAttribute("href")).toBe("/projects/p-1/overview");

    // 创作进度：文案待完成 = 1
    expect(screen.getByText("文案待完成")).toBeTruthy();

    // 系统状态：迁移版本 v3、未读 1
    expect(await screen.findByText("v3")).toBeTruthy();
    const unreadPanel = screen.getByLabelText("未读通知");
    expect(within(unreadPanel).getByText("1")).toBeTruthy();
  });

  it("项目列表失败：对应分区展示错误与重试，其他分区不阻塞", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_list") {
        return Promise.reject({ code: "DB_BUSY", message: "数据库繁忙", trace_id: "trace-1" });
      }
      if (cmd === "app_bootstrap") return bootstrapPayload();
      return emptyPage();
    });

    renderDashboard();

    expect((await screen.findAllByText(/数据库繁忙/)).length).toBeGreaterThan(0);
    const retryButtons = screen.getAllByRole("button", { name: "重试" });
    expect(retryButtons.length).toBeGreaterThan(0);
    // 系统状态分区仍正常渲染
    expect(await screen.findByText(/sqlite/)).toBeTruthy();
  });
});
