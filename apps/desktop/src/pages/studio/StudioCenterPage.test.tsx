/**
 * 脚本与分镜中心页面测试（W5-05、docs/18 §2.2/§4.1 `/studio`、docs/19 §5.2、docs/02 CREA-003/004）：
 * 三页签列表 / 空态 / 错误态重试 / 状态与项目筛选 / 定位跳转 / 待审核页签显式空态。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  ProjectDto,
  ScriptDto,
  StoryboardVersionDto,
} from "../../ipc/bindings";
import { StudioCenterPage } from "./StudioCenterPage";

const mocks = vi.hoisted(() => ({
  scriptList: vi.fn(),
  storyboardList: vi.fn(),
  projectList: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

function page<T>(items: T[]) {
  return { items, total: items.length, page: 1, page_size: 20 };
}

function makeScript(overrides: Partial<ScriptDto> = {}): ScriptDto {
  return {
    id: "sc1",
    project_id: "p1",
    title: "文案甲",
    current_version_id: "sv1",
    script_status: "draft",
    revision: 1,
    version_number: 1,
    plain_text: "开场与正文",
    created_at: "2027-01-01T08:00:00Z",
    updated_at: "2027-01-01T09:00:00Z",
    ...overrides,
  };
}

function makeStoryboard(overrides: Partial<StoryboardVersionDto> = {}): StoryboardVersionDto {
  return {
    id: "sb1",
    project_id: "p1",
    script_version_id: "sv1",
    version_number: 1,
    revision: 0,
    total_duration_ms: 12000,
    storyboard_status: "draft",
    restored_from_version_id: null,
    created_by: null,
    created_at: "2027-01-01T08:30:00Z",
    shots: [],
    ...overrides,
  };
}

function makeProject(overrides: Partial<ProjectDto> = {}): ProjectDto {
  return {
    id: "p1",
    project_code: "PJ-001",
    project_name: "项目甲",
    creator_account_id: "a1",
    platform_id: "pl1",
    description: null,
    content_type: "短视频",
    primary_goal: null,
    target_audience: null,
    project_status: "scripting",
    current_stage: "script",
    planned_publish_at: null,
    actual_publish_at: null,
    revision: 1,
    created_at: "2027-01-01T07:00:00Z",
    updated_at: "2027-01-01T07:00:00Z",
    archived_at: null,
    ...overrides,
  };
}

function RouteProbe() {
  const location = useLocation();
  return <div data-testid="route-probe">{`${location.pathname}${location.search}`}</div>;
}

function renderPage(initialEntry = "/studio") {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[initialEntry]}>
        <Routes>
          <Route path="/studio" element={<StudioCenterPage />} />
          <Route path="/projects/:projectId/script" element={<RouteProbe />} />
          <Route path="/projects/:projectId/storyboard" element={<RouteProbe />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.scriptList.mockResolvedValue(page([]));
  mocks.storyboardList.mockResolvedValue(page([]));
  mocks.projectList.mockResolvedValue(page([makeProject()]));
});

describe("脚本与分镜中心", () => {
  it("空库渲染三页签与各空态，不填充假数据", async () => {
    renderPage();
    expect(await screen.findByRole("heading", { name: "脚本与分镜" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "全部文案" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "分镜" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "待审核" })).toBeTruthy();
    expect(await screen.findByText("暂无文案")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "分镜" }));
    expect(await screen.findByText("暂无分镜")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "待审核" }));
    expect(await screen.findByText("暂无待审核内容")).toBeTruthy();
    expect(screen.getByText(/AI 产出物审核与执行前审批链路的后端命令随 W3 阶段卡接入/)).toBeTruthy();
  });

  it("文案列表展示项目 / 版本 / 状态，点击行定位到项目文案阶段并聚焦版本", async () => {
    mocks.scriptList.mockResolvedValue(page([makeScript(), makeScript({ id: "sc2", title: "文案乙" })]));

    renderPage();
    expect(await screen.findByText("文案甲")).toBeTruthy();
    expect(screen.getByText("文案乙")).toBeTruthy();
    expect(screen.getAllByText("项目甲").length).toBeGreaterThan(0);
    expect(screen.getAllByText("草稿").length).toBe(2);
    expect(screen.getAllByText("v1").length).toBe(2);

    fireEvent.click(screen.getByText("文案甲"));
    await waitFor(() =>
      expect(screen.getByTestId("route-probe").textContent).toBe(
        "/projects/p1/script?focus=script_version:sv1",
      ),
    );
  });

  it("分镜列表展示版本 / 时长 / 状态，镜头数缺失显示 —，点击定位到分镜阶段", async () => {
    mocks.storyboardList.mockResolvedValue(page([makeStoryboard()]));

    renderPage();
    fireEvent.click(screen.getByRole("tab", { name: "分镜" }));
    expect(await screen.findByText("v1")).toBeTruthy();
    expect(screen.getByText("12s")).toBeTruthy();
    expect(screen.getByText("草稿")).toBeTruthy();
    // 列表摘要不带镜头计数，缺失展示 —，不按 0 计。
    expect(screen.getAllByText("—").length).toBeGreaterThan(0);

    fireEvent.click(screen.getByText("项目甲"));
    await waitFor(() =>
      expect(screen.getByTestId("route-probe").textContent).toBe(
        "/projects/p1/storyboard?focus=storyboard_version:sb1",
      ),
    );
  });

  it("状态筛选在前端过滤已通过文案，未通过项不展示", async () => {
    mocks.scriptList.mockResolvedValue(
      page([
        makeScript({ id: "sc1", title: "草稿文案" }),
        makeScript({ id: "sc2", title: "通过文案", script_status: "approved", version_number: 2 }),
      ]),
    );

    renderPage();
    await screen.findByText("草稿文案");

    fireEvent.click(screen.getByLabelText("按状态筛选"));
    fireEvent.click(screen.getByRole("option", { name: "已通过" }));

    await waitFor(() => {
      expect(screen.queryByText("草稿文案")).toBeNull();
      expect(screen.getByText("通过文案")).toBeTruthy();
    });
  });

  it("待审核页签不调用文案 / 分镜列表命令", async () => {
    renderPage();
    await screen.findByText("暂无文案");
    expect(mocks.scriptList).toHaveBeenCalledTimes(1);
    expect(mocks.storyboardList).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("tab", { name: "待审核" }));
    await screen.findByText("暂无待审核内容");
    expect(mocks.scriptList).toHaveBeenCalledTimes(1);
    expect(mocks.storyboardList).not.toHaveBeenCalled();
  });

  it("列表失败展示错误态并可重试", async () => {
    let listShouldFail = true;
    mocks.scriptList.mockImplementation(() => {
      if (listShouldFail) {
        return Promise.reject({ code: "DB_BUSY", message: "数据库繁忙，请稍后重试", trace_id: "trace-1" });
      }
      return Promise.resolve(page([makeScript()]));
    });

    renderPage();
    expect(await screen.findByText("数据库繁忙，请稍后重试")).toBeTruthy();
    listShouldFail = false;
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(await screen.findByText("文案甲")).toBeTruthy();
  });
});
