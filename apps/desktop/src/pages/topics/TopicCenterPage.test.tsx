/**
 * 选题中心页面测试（W5-02、docs/18 §2.2、docs/19 §4.1）：
 * 列表 / 创建 / 详情 / 空态 / 错误态重试 / 灵感转选题 / 选题转项目 / 路由详情 / 受限动作不调用命令。
 */

import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { InspirationDto, PageResult, TopicDto } from "../../ipc/bindings";
import { TopicCenterPage } from "./TopicCenterPage";

const mocks = vi.hoisted(() => ({
  topicList: vi.fn(),
  topicGet: vi.fn(),
  topicCreate: vi.fn(),
  topicUpdate: vi.fn(),
  topicArchive: vi.fn(),
  topicConvertToProject: vi.fn(),
  inspirationList: vi.fn(),
  inspirationGet: vi.fn(),
  inspirationCreate: vi.fn(),
  inspirationUpdate: vi.fn(),
  inspirationArchive: vi.fn(),
  inspirationConvertToTopic: vi.fn(),
  accountList: vi.fn(),
  platformList: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

function makeTopic(overrides: Partial<TopicDto> = {}): TopicDto {
  return {
    id: "t1",
    title: "选题甲",
    core_angle: "核心观点甲",
    target_audience: "目标受众",
    audience_need: "受众需求",
    content_value: "内容价值",
    differentiation: "差异化",
    content_type: "短视频",
    marketing_goal: "曝光",
    priority: "high",
    topic_status: "pending_project",
    revision: 1,
    created_at: "2027-01-01T08:00:00Z",
    updated_at: "2027-01-01T09:00:00Z",
    ...overrides,
  };
}

function makeInspiration(overrides: Partial<InspirationDto> = {}): InspirationDto {
  return {
    id: "i1",
    title: "灵感甲",
    content: "灵感内容甲",
    source_type: "社群",
    source_url: "https://example.com/i1",
    captured_at: "2027-01-01T07:00:00Z",
    created_at: "2027-01-01T07:00:00Z",
    ...overrides,
  };
}

function page<T>(items: T[]): PageResult<T> {
  return { items, total: items.length, page: 1, page_size: 20 };
}

function renderPage(initialEntry = "/topics") {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[initialEntry]}>
        <Routes>
          <Route path="/topics/:topicId" element={<TopicCenterPage />} />
          <Route path="/topics/*" element={<TopicCenterPage />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

function makeAccount(overrides: Partial<{ id: string; name: string; platform_id: string; status: string }>) {
  return {
    id: "a1",
    name: "账号甲",
    platform_id: "p1",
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
    created_at: "2027-01-01T07:00:00Z",
    updated_at: "2027-01-01T07:00:00Z",
    ...overrides,
  };
}

describe("选题中心", () => {
  it("空库渲染三页签与各空态，不填充假数据", async () => {
    mocks.topicList.mockResolvedValue(page([]));
    mocks.inspirationList.mockResolvedValue(page([]));

    renderPage();

    expect(await screen.findByRole("heading", { name: "选题中心" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "选题" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "灵感" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "选题日历" })).toBeTruthy();
    expect(await screen.findByText("暂无选题")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "灵感" }));
    expect(await screen.findByText("暂无灵感")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "选题日历" }));
    expect(await screen.findByText("选题日历暂不可用")).toBeTruthy();
  });

  it("选题列表展示状态 / 优先级 / 类型，点击行打开详情抽屉", async () => {
    mocks.topicList.mockResolvedValue(page([makeTopic(), makeTopic({ id: "t2", title: "选题乙" })]));
    mocks.topicGet.mockResolvedValue(makeTopic());

    renderPage();

    expect(await screen.findByText("选题甲")).toBeTruthy();
    expect(screen.getByText("选题乙")).toBeTruthy();
    expect(screen.getAllByText("待立项").length).toBe(2);
    expect(screen.getAllByText("高").length).toBe(2);
    expect(screen.getAllByText("短视频").length).toBe(2);

    fireEvent.click(screen.getByText("选题甲"));
    await waitFor(() => expect(mocks.topicGet).toHaveBeenCalledWith("t1"));
    const dialog = await screen.findByRole("dialog", { name: "选题甲" });
    expect(within(dialog).getByText("核心观点甲")).toBeTruthy();
  });

  it("新建选题：填写标题提交后调用 topic_create 并刷新列表", async () => {
    mocks.topicList.mockResolvedValue(page([]));
    mocks.topicCreate.mockResolvedValue(makeTopic({ id: "t-new", title: "新选题" }));

    renderPage();
    await screen.findByText("暂无选题");

    fireEvent.click(screen.getAllByRole("button", { name: /新建选题/ })[0]);
    const titleInput = await screen.findByLabelText("选题名称");
    fireEvent.change(titleInput, { target: { value: "新选题" } });
    fireEvent.click(screen.getByRole("button", { name: "创建选题" }));

    await waitFor(() =>
      expect(mocks.topicCreate).toHaveBeenCalledWith(
        expect.objectContaining({ title: "新选题" }),
      ),
    );
    await waitFor(() => expect(mocks.topicList).toHaveBeenCalledTimes(2));
  });

  it("灵感页转选题：对话框提交后调用 inspiration_convert_to_topic", async () => {
    mocks.topicList.mockResolvedValue(page([]));
    mocks.inspirationList.mockResolvedValue(page([makeInspiration()]));
    mocks.inspirationConvertToTopic.mockResolvedValue(makeTopic());

    renderPage();
    fireEvent.click(screen.getByRole("tab", { name: "灵感" }));
    expect(await screen.findByText("灵感甲")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "转选题" }));
    expect(await screen.findByRole("dialog", { name: "灵感转为选题" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "生成选题" }));

    await waitFor(() =>
      expect(mocks.inspirationConvertToTopic).toHaveBeenCalledWith({
        inspiration_id: "i1",
        title: "灵感甲",
        core_angle: "灵感内容甲",
      }),
    );
  });

  it("选题列表失败展示错误态并可重试", async () => {
    mocks.topicList
      .mockRejectedValueOnce({ code: "DB_BUSY", message: "数据库繁忙，请稍后重试", trace_id: "trace-1" })
      .mockResolvedValueOnce(page([makeTopic()]));

    renderPage();
    expect(await screen.findByText("数据库繁忙，请稍后重试")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    await waitFor(() => expect(mocks.topicList).toHaveBeenCalledTimes(2));
    expect(await screen.findByText("选题甲")).toBeTruthy();
  });

  it("路由 /topics/:topicId 打开选题详情抽屉", async () => {
    mocks.topicList.mockResolvedValue(page([]));
    mocks.topicGet.mockResolvedValue(makeTopic({ id: "t-9", title: "路由选题" }));

    renderPage("/topics/t-9");
    await waitFor(() => expect(mocks.topicGet).toHaveBeenCalledWith("t-9"));
    expect(await screen.findByText("路由选题")).toBeTruthy();
  });

  it("选题转项目：选择账号与平台后提交 topic_convert_to_project", async () => {
    mocks.topicList.mockResolvedValue(page([makeTopic()]));
    mocks.accountList.mockResolvedValue(page([makeAccount({})]));
    mocks.platformList.mockResolvedValue([
      { id: "p1", platform_code: "douyin", platform_name: "抖音", platform_type: "short_video", status: "active" },
    ]);
    mocks.topicConvertToProject.mockResolvedValue({ id: "prj-1" });

    renderPage();
    await screen.findByText("选题甲");
    fireEvent.click(screen.getByRole("button", { name: "转项目" }));

    expect(await screen.findByRole("dialog", { name: "选题转为内容项目" })).toBeTruthy();
    await waitFor(() => expect(mocks.accountList).toHaveBeenCalled());

    fireEvent.click(screen.getByLabelText("创作者账号"));
    fireEvent.click(screen.getByRole("option", { name: "账号甲" }));
    fireEvent.click(screen.getByLabelText("平台"));
    fireEvent.click(screen.getByRole("option", { name: "抖音" }));
    fireEvent.click(screen.getByRole("button", { name: "转为项目" }));

    await waitFor(() =>
      expect(mocks.topicConvertToProject).toHaveBeenCalledWith({
        topic_id: "t1",
        project_name: "选题甲",
        creator_account_id: "a1",
        platform_id: "p1",
      }),
    );
  });

  it("灵感详情抽屉的编辑 / 归档为禁用态，不调用灵感更新 / 归档命令", async () => {
    mocks.topicList.mockResolvedValue(page([]));
    mocks.inspirationList.mockResolvedValue(page([makeInspiration()]));
    mocks.inspirationGet.mockResolvedValue(makeInspiration());

    renderPage();
    fireEvent.click(screen.getByRole("tab", { name: "灵感" }));
    await screen.findByText("灵感甲");

    fireEvent.click(screen.getByText("灵感甲"));
    await waitFor(() => expect(mocks.inspirationGet).toHaveBeenCalledWith("i1"));

    const editButton = await screen.findByRole("button", { name: "编辑" });
    const archiveButton = screen.getByRole("button", { name: "归档" });
    expect(editButton.hasAttribute("disabled")).toBe(true);
    expect(archiveButton.hasAttribute("disabled")).toBe(true);
    fireEvent.click(editButton);
    fireEvent.click(archiveButton);
    expect(mocks.inspirationUpdate).not.toHaveBeenCalled();
    expect(mocks.inspirationArchive).not.toHaveBeenCalled();
  });
});
