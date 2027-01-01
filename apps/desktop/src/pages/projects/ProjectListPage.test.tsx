import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ProjectListPage } from "./ProjectListPage";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";

function makeProject() {
  return {
    id: "p-1",
    project_code: "PJ-001",
    project_name: "秋季新品短视频",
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

const PLATFORM = {
  id: "pl-1",
  platform_code: "DY",
  platform_name: "抖音",
  platform_type: "short_video",
  status: "active",
  created_at: NOW,
  updated_at: NOW,
};

function emptyPage<T>(): { items: T[]; total: number; page: number; page_size: number } {
  return { items: [], total: 0, page: 1, page_size: 20 };
}

function mockInvoke(impl: (cmd: string) => unknown) {
  invokeMock.mockImplementation((cmd: string) => Promise.resolve(impl(cmd)));
}

function renderList() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={["/projects"]}>
        <ProjectListPage />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("ProjectListPage 内容项目列表（W4-05）", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("有数据：卡片展示项目名称、账号与平台映射，不渲染假数据", async () => {
    mockInvoke((cmd) => {
      switch (cmd) {
        case "project_list":
          return { items: [makeProject()], total: 1, page: 1, page_size: 20 };
        case "account_list":
          return { items: [makeAccount()], total: 1, page: 1, page_size: 100 };
        case "platform_list":
          return [PLATFORM];
        default:
          return emptyPage();
      }
    });

    renderList();

    expect(await screen.findByRole("heading", { name: "内容项目" })).toBeTruthy();
    const link = await screen.findByRole("link", { name: /进入项目 秋季新品短视频/ });
    expect(link.getAttribute("href")).toBe("/projects/p-1/overview");
    expect(screen.getByText("账号甲")).toBeTruthy();
    expect(screen.getByText("抖音")).toBeTruthy();
    expect(screen.getByText("类型：短视频")).toBeTruthy();
  });

  it("空库：展示引导空状态与新建入口，不填充假数据", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_list") return emptyPage();
      if (cmd === "account_list") return emptyPage();
      if (cmd === "platform_list") return [];
      return emptyPage();
    });

    renderList();

    expect(await screen.findByText("还没有内容项目")).toBeTruthy();
    expect(screen.getAllByRole("link", { name: /新建/ }).length).toBeGreaterThan(0);
  });

  it("列表失败：展示错误与重试，不渲染项目卡片", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_list") {
        return Promise.reject({ code: "DB_BUSY", message: "数据库繁忙", trace_id: "trace-1" });
      }
      if (cmd === "account_list") return emptyPage();
      if (cmd === "platform_list") return [];
      return emptyPage();
    });

    renderList();

    expect(await screen.findByText("数据库繁忙")).toBeTruthy();
    expect(screen.getByRole("button", { name: "重试" })).toBeTruthy();
  });

  it("视图切换：表格视图展示项目行，看板视图按阶段分列", async () => {
    mockInvoke((cmd) => {
      switch (cmd) {
        case "project_list":
          return { items: [makeProject()], total: 1, page: 1, page_size: 20 };
        case "account_list":
          return { items: [makeAccount()], total: 1, page: 1, page_size: 100 };
        case "platform_list":
          return [PLATFORM];
        default:
          return emptyPage();
      }
    });

    renderList();
    await screen.findByRole("link", { name: /进入项目 秋季新品短视频/ });

    fireEvent.click(screen.getByRole("button", { name: "表格" }));
    const table = await screen.findByRole("table");
    expect(within(table).getByText("秋季新品短视频")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "看板" }));
    expect(await screen.findByText("文案")).toBeTruthy();
  });
});
