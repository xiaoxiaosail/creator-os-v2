import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter, Navigate, Route, Routes } from "react-router-dom";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../shared/ui";
import { ProjectWorkspacePage } from "./ProjectWorkspacePage";
import { StagePlaceholderPage } from "./StagePlaceholderPage";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";
const PROJECT_ID = "123e4567-e89b-42d3-a567-426614174000";

function makeProject(overrides: Partial<Record<string, unknown>> = {}) {
  return {
    id: PROJECT_ID,
    project_code: "PJ-001",
    project_name: "秋季新品短视频",
    creator_account_id: "a-1",
    platform_id: "pl-1",
    description: null,
    content_type: "短视频",
    primary_goal: null,
    target_audience: "25-35 岁女性",
    project_status: "scripting",
    current_stage: "script",
    planned_publish_at: null,
    actual_publish_at: null,
    revision: 1,
    created_at: NOW,
    updated_at: NOW,
    archived_at: null,
    ...overrides,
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

function makePlatform() {
  return {
    id: "pl-1",
    platform_code: "DY",
    platform_name: "抖音",
    platform_type: "short_video",
    status: "active",
    created_at: NOW,
    updated_at: NOW,
  };
}

function mockInvoke(impl: (cmd: string, args?: unknown) => unknown) {
  invokeMock.mockImplementation((cmd: string, args?: unknown) => Promise.resolve(impl(cmd, args)));
}

function renderWorkspace(initialEntry: string) {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={[initialEntry]}>
          <Routes>
            <Route path="/projects/:projectId" element={<ProjectWorkspacePage />}>
              <Route index element={<Navigate to="overview" replace />} />
              <Route path="overview" element={<StagePlaceholderPage />} />
              <Route path="script" element={<StagePlaceholderPage />} />
              <Route path="storyboard" element={<StagePlaceholderPage />} />
              <Route path="history" element={<StagePlaceholderPage />} />
              <Route path="*" element={<div>404</div>} />
            </Route>
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

function installMemoryStorage() {
  const mem = new Map<string, string>();
  Object.defineProperty(window, "localStorage", {
    configurable: true,
    value: {
      getItem: (key: string) => (mem.has(key) ? mem.get(key)! : null),
      setItem: (key: string, value: string) => mem.set(key, String(value)),
      removeItem: (key: string) => mem.delete(key),
      clear: () => mem.clear(),
    },
  });
}

describe("ProjectWorkspacePage 项目工作台框架（W4-06）", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    installMemoryStorage();
  });

  it("加载成功：头部展示项目名 / 状态 / 账号 / 平台 / 类型 / 当前阶段，阶段条 14 项且当前高亮，Outlet 渲染子阶段占位", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_get") return makeProject();
      if (cmd === "account_get") return makeAccount();
      if (cmd === "platform_list") return [makePlatform()];
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/overview`);

    expect(await screen.findByRole("heading", { name: "秋季新品短视频" })).toBeTruthy();
    expect(screen.getByText("文案待完成")).toBeTruthy();
    await screen.findByText("账号甲");
    await screen.findByText("抖音");
    expect(screen.getByText("短视频")).toBeTruthy();

    const stageNav = screen.getByLabelText("项目阶段导航");
    const stageLinks = within(stageNav).getAllByRole("link");
    expect(stageLinks).toHaveLength(14);
    const current = within(stageNav).getByRole("link", { name: /文案/ });
    expect(current.getAttribute("aria-current")).toBe("page");
    expect(current.getAttribute("href")).toBe(`/projects/${PROJECT_ID}/script`);

    // 子路由 Outlet 渲染概览占位页
    expect(await screen.findByRole("heading", { name: "概览" })).toBeTruthy();
    // 右侧上下文面板骨架可见
    expect(screen.getByLabelText("上下文面板")).toBeTruthy();
  });

  it("账号 / 平台解析失败时回退空值，不渲染原始 id", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_get") return makeProject();
      if (cmd === "account_get") return Promise.reject({ code: "NOT_FOUND", message: "账号不存在", trace_id: "" });
      if (cmd === "platform_list") return [];
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/overview`);

    await screen.findByRole("heading", { name: "秋季新品短视频" });
    const meta = screen.getAllByText("—");
    expect(meta.length).toBeGreaterThanOrEqual(2);
  });

  it("项目查询失败：可重试错误展示错误态与重试按钮，重试后重新取数", async () => {
    let projectGetCalls = 0;
    mockInvoke((cmd) => {
      if (cmd === "project_get") {
        projectGetCalls += 1;
        if (projectGetCalls === 1) {
          return Promise.reject({ code: "DB_BUSY", message: "数据库繁忙", trace_id: "trace-1" });
        }
        return makeProject();
      }
      if (cmd === "account_get") return makeAccount();
      if (cmd === "platform_list") return [makePlatform()];
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/overview`);

    expect(await screen.findByText("数据库繁忙")).toBeTruthy();
    const retry = screen.getByRole("button", { name: "重试" });
    fireEvent.click(retry);
    expect(await screen.findByRole("heading", { name: "秋季新品短视频" })).toBeTruthy();
  });

  it("项目不存在：展示不可重试的不存在提示，不渲染重试按钮", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_get") {
        return Promise.reject({ code: "PROJECT_NOT_FOUND", message: "项目不存在或已归档", trace_id: "" });
      }
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/overview`);

    expect(await screen.findByText("项目不存在或已归档")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "重试" })).toBeNull();
  });

  it("路由参数非法：不发起 IPC，展示参数错误与返回入口", async () => {
    renderWorkspace("/projects/not-a-uuid/overview");
    expect(await screen.findByText("项目地址不合法")).toBeTruthy();
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it("推进到下一阶段：调用后端阶段推进命令，携带 revision 与目标阶段，成功提示；不前端伪造成功", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_get") return makeProject();
      if (cmd === "account_get") return makeAccount();
      if (cmd === "platform_list") return [makePlatform()];
      if (cmd === "project_stage_advance") {
        return makeProject({ current_stage: "storyboard", revision: 2 });
      }
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/script`);
    await screen.findByRole("heading", { name: "秋季新品短视频" });

    fireEvent.click(screen.getByRole("button", { name: "推进到下一阶段" }));

    await waitFor(() => {
      const advanceCall = invokeMock.mock.calls.find(([c]) => c === "project_stage_advance");
      expect(advanceCall).toBeTruthy();
      expect(advanceCall?.[1]).toMatchObject({
        payload: { id: PROJECT_ID, expected_revision: 1, target_stage: "storyboard" },
      });
    });
    expect(await screen.findByText("阶段已推进")).toBeTruthy();
  });

  it("阶段推进被后端拒绝：错误映射为提示，不更新本地状态", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_get") return makeProject();
      if (cmd === "account_get") return makeAccount();
      if (cmd === "platform_list") return [makePlatform()];
      if (cmd === "project_stage_advance") {
        return Promise.reject({ code: "WORKFLOW_STATE_INVALID", message: "工作流状态不合法", trace_id: "trace-9" });
      }
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/script`);
    await screen.findByRole("heading", { name: "秋季新品短视频" });

    fireEvent.click(screen.getByRole("button", { name: "推进到下一阶段" }));
    expect(await screen.findByText("工作流状态不合法")).toBeTruthy();
  });

  it("末阶段：推进按钮禁用，不展示可推进操作", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_get") return makeProject({ current_stage: "history" });
      if (cmd === "account_get") return makeAccount();
      if (cmd === "platform_list") return [makePlatform()];
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/history`);
    await screen.findByRole("heading", { name: "秋季新品短视频" });

    const advance = screen.getByRole("button", { name: "推进到下一阶段" });
    expect(advance.hasAttribute("disabled")).toBe(true);
  });

  it("右侧面板开关：关闭后面板卸载并持久化关闭状态，头部开关可重新打开", async () => {
    mockInvoke((cmd) => {
      if (cmd === "project_get") return makeProject();
      if (cmd === "account_get") return makeAccount();
      if (cmd === "platform_list") return [makePlatform()];
      return null;
    });

    renderWorkspace(`/projects/${PROJECT_ID}/overview`);
    await screen.findByLabelText("上下文面板");

    fireEvent.click(screen.getByRole("button", { name: "关闭上下文面板" }));
    expect(screen.queryByLabelText("上下文面板")).toBeNull();
    expect(window.localStorage.getItem("workspace.context-panel.open")).toBe("0");

    fireEvent.click(screen.getByRole("button", { name: "切换上下文面板" }));
    expect(await screen.findByLabelText("上下文面板")).toBeTruthy();
    expect(window.localStorage.getItem("workspace.context-panel.open")).toBe("1");
  });
});
