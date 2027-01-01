import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { NewProjectWizardPage } from "./NewProjectWizardPage";
import { ToastProvider } from "../../shared/ui/toast/ToastProvider";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";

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
  return { items: [], total: 0, page: 1, page_size: 100 };
}

function renderWizard() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={["/projects/new"]}>
          <Routes>
            <Route path="/projects/new" element={<NewProjectWizardPage />} />
            <Route path="/projects/:projectId/overview" element={<div>概览页 p-1</div>} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

describe("NewProjectWizardPage 新建项目向导（W4-05）", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("第一步：必填为空时拦截下一步并展示校验错误", async () => {
    invokeMock.mockImplementation((cmd: string) =>
      Promise.resolve(cmd === "account_list" ? emptyPage() : cmd === "platform_list" ? [] : emptyPage()),
    );

    renderWizard();
    expect(await screen.findByRole("heading", { name: "新建内容项目" })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "下一步" }));

    expect(await screen.findByText("请输入项目名称")).toBeTruthy();
    expect(screen.getByText("请选择所属账号")).toBeTruthy();
    expect(screen.getByText("请选择发布平台")).toBeTruthy();
    // 仍停留在基础信息步骤
    expect(screen.getByRole("group", { name: "基础信息" })).toBeTruthy();
  });

  it("完整流程：填写基础信息 → 内容目标 → 创建成功后跳转项目概览", async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "account_list") return { items: [makeAccount()], total: 1, page: 1, page_size: 100 };
      if (cmd === "platform_list") return [PLATFORM];
      if (cmd === "project_create") {
        return Promise.resolve({
          id: "p-1",
          project_code: "PJ-001",
          project_name: "秋季新品短视频",
          creator_account_id: "a-1",
          platform_id: "pl-1",
          description: null,
          content_type: "短视频",
          primary_goal: null,
          target_audience: "25-35 岁女性",
          project_status: "inspiration",
          current_stage: "inspiration",
          planned_publish_at: null,
          actual_publish_at: null,
          revision: 1,
          created_at: NOW,
          updated_at: NOW,
          archived_at: null,
        });
      }
      return emptyPage();
    });

    renderWizard();
    await screen.findByRole("heading", { name: "新建内容项目" });

    // 第一步：填写名称并选择账号 / 平台
    fireEvent.change(screen.getByRole("textbox", { name: /项目名称/ }), { target: { value: "秋季新品短视频" } });
    fireEvent.click(screen.getByRole("button", { name: "所属账号" }));
    fireEvent.click(await screen.findByRole("option", { name: "账号甲" }));
    fireEvent.click(screen.getByRole("button", { name: "发布平台" }));
    fireEvent.click(await screen.findByRole("option", { name: "抖音" }));

    fireEvent.click(screen.getByRole("button", { name: "下一步" }));

    // 第二步：填写可选目标
    expect(await screen.findByRole("group", { name: "内容目标" })).toBeTruthy();
    fireEvent.change(screen.getByRole("textbox", { name: /目标受众/ }), { target: { value: "25-35 岁女性" } });
    fireEvent.click(screen.getByRole("button", { name: "下一步" }));

    // 第三步：创建方式（空白项目）→ 提交
    expect(await screen.findByRole("group", { name: "创建方式" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "创建项目" }));

    expect(await screen.findByText("概览页 p-1")).toBeTruthy();
    const createCall = invokeMock.mock.calls.find(([cmd]) => cmd === "project_create");
    expect(createCall).toBeTruthy();
    expect(createCall?.[1]).toMatchObject({
      payload: {
        project_name: "秋季新品短视频",
        creator_account_id: "a-1",
        platform_id: "pl-1",
        target_audience: "25-35 岁女性",
      },
    });
  });
});
