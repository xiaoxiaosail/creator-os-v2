/**
 * 通知中心抽屉测试（docs/05 §10.8、docs/18 §2.3）：
 * 列表 / 未读筛选 / 单击标记已读并跳转 / 全部已读 / 空态 / 错误重试。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, useLocation } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { describe, expect, it, vi, beforeEach } from "vitest";
import type { NotificationEntry, PageResult } from "../../ipc/bindings";
import { ToastProvider } from "../ui/toast/ToastProvider";
import { NotificationPanel } from "./NotificationPanel";

const mocks = vi.hoisted(() => ({
  notificationList: vi.fn(),
  notificationMarkRead: vi.fn(),
  notificationMarkAllRead: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({
  commands: mocks,
}));

function makeItem(overrides: Partial<NotificationEntry>): NotificationEntry {
  return {
    id: "n1",
    notification_type: "ai_task_completed",
    title: "任务完成",
    body: "脚本初稿已生成",
    related_object_type: "ai_task",
    related_object_id: "t-1",
    read_at: null,
    created_at: "2027-01-01T08:00:00Z",
    ...overrides,
  };
}

function makePage(items: NotificationEntry[]): PageResult<NotificationEntry> {
  return { items, total: items.length, page: 1, page_size: 20 };
}

function LocationProbe() {
  const location = useLocation();
  return <div data-testid="location">{location.pathname}</div>;
}

function renderPanel(open = true) {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={["/"]}>
          <LocationProbe />
          <NotificationPanel open={open} onClose={() => undefined} />
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

describe("NotificationPanel 通知中心", () => {
  it("渲染全部通知并展示未读标识", async () => {
    mocks.notificationList.mockResolvedValue(
      makePage([
        makeItem({ id: "n1", read_at: null }),
        makeItem({ id: "n2", notification_type: "approval", title: "待审批", related_object_type: "approval", read_at: "2027-01-01T07:00:00Z" }),
      ]),
    );
    renderPanel();

    const first = await screen.findByLabelText("查看通知：任务完成");
    expect(first.textContent).toContain("未读");
    expect(screen.getByText("待审批")).toBeTruthy();
    expect(mocks.notificationList).toHaveBeenCalledWith({ page: 1, page_size: 20 }, null);
  });

  it("切换到未读筛选时以 onlyUnread=true 查询", async () => {
    mocks.notificationList.mockResolvedValue(makePage([makeItem({ id: "n1" })]));
    renderPanel();
    await screen.findByLabelText("查看通知：任务完成");

    fireEvent.click(screen.getByRole("button", { name: "未读" }));
    await waitFor(() => {
      expect(mocks.notificationList).toHaveBeenLastCalledWith({ page: 1, page_size: 20 }, true);
    });
  });

  it("单击未读通知：标记已读并跳转关联对象路由", async () => {
    mocks.notificationMarkRead.mockResolvedValue(null);
    mocks.notificationList.mockResolvedValue(makePage([makeItem({ id: "n1", related_object_id: "t-1" })]));
    renderPanel();

    const item = await screen.findByLabelText("查看通知：任务完成");
    fireEvent.click(item);

    await waitFor(() => expect(mocks.notificationMarkRead).toHaveBeenCalledWith("n1"));
    await waitFor(() =>
      expect(screen.getByTestId("location").textContent).toBe("/ai/tasks/t-1"),
    );
  });

  it("已读通知不再调用标记已读", async () => {
    mocks.notificationList.mockResolvedValue(
      makePage([makeItem({ id: "n2", read_at: "2027-01-01T07:00:00Z" })]),
    );
    renderPanel();
    const item = await screen.findByLabelText("查看通知：任务完成");
    fireEvent.click(item);
    expect(mocks.notificationMarkRead).not.toHaveBeenCalled();
  });

  it("未登记关联类型：只标记已读，不跳转", async () => {
    mocks.notificationMarkRead.mockResolvedValue(null);
    mocks.notificationList.mockResolvedValue(
      makePage([makeItem({ id: "n3", related_object_type: "webhook", related_object_id: "x" })]),
    );
    renderPanel();
    const item = await screen.findByLabelText("查看通知：任务完成");
    fireEvent.click(item);
    await waitFor(() => expect(mocks.notificationMarkRead).toHaveBeenCalledWith("n3"));
    expect(screen.getByTestId("location").textContent).toBe("/");
  });

  it("全部标为已读调用对应命令", async () => {
    mocks.notificationMarkAllRead.mockResolvedValue(3);
    mocks.notificationList.mockResolvedValue(makePage([makeItem({ id: "n1" })]));
    renderPanel();
    await screen.findByLabelText("查看通知：任务完成");

    fireEvent.click(screen.getByRole("button", { name: /全部标为已读/ }));
    await waitFor(() => expect(mocks.notificationMarkAllRead).toHaveBeenCalledTimes(1));
  });

  it("空列表展示空状态，不填充假数据", async () => {
    mocks.notificationList.mockResolvedValue(makePage([]));
    renderPanel();
    expect(await screen.findByText("暂无通知")).toBeTruthy();
  });

  it("列表失败展示错误态并可重试", async () => {
    mocks.notificationList
      .mockRejectedValueOnce({ code: "DB_BUSY", message: "数据库繁忙，请稍后重试", trace_id: "trace-1" })
      .mockResolvedValueOnce(makePage([makeItem({ id: "n1" })]));
    renderPanel();

    expect(await screen.findByText("数据库繁忙，请稍后重试")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    await waitFor(() => expect(mocks.notificationList).toHaveBeenCalledTimes(2));
    expect(await screen.findByLabelText("查看通知：任务完成")).toBeTruthy();
  });
});
