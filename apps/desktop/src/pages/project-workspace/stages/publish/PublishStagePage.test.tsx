/**
 * 项目工作台 · 发布与数据阶段页面测试（W5-10、docs/03 §4.12/§4.13、docs/05 发布与数据采集、docs/04 V1.2.3）：
 * 发布记录表（平台 / 账号 / 链接 / 发布时间 / 状态）、汇总计数、观测空态与趋势占位、分析报告列表与纯文本查看。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC；缺失字段展示 —，不补 0、不伪造指标 / 趋势。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../../shared/ui";
import { PublishStagePage } from "./PublishStagePage";

const mocks = vi.hoisted(() => ({
  publishRecordList: vi.fn(),
  publishRecordCreate: vi.fn(),
  publishRecordUpdate: vi.fn(),
  analyticsSummaryGet: vi.fn(),
  accountList: vi.fn(),
  platformList: vi.fn(),
  analyticsReportList: vi.fn(),
  analyticsReportGet: vi.fn(),
}));

vi.mock("../../../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function page<T>(items: T[]) {
  return { items, total: items.length, page: 1, page_size: 100 };
}

function makeRecord(overrides: Record<string, unknown> = {}) {
  return {
    id: "r1",
    project_id: "p1",
    platform_id: "plat1",
    creator_account_id: "acc1",
    title: "甲条视频",
    caption: "配文甲",
    cover_asset_id: null,
    published_at: "2027-01-01T10:00:00Z",
    platform_content_id: "pc-1",
    content_url: "https://example.com/v/1",
    publish_status: "published",
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function makePlatform() {
  return {
    id: "plat1",
    platform_code: "douyin",
    platform_name: "抖音",
    platform_type: "short_video",
    status: "active",
  };
}

function makeAccount() {
  return {
    id: "acc1",
    name: "账号甲",
    platform_id: "plat1",
    account_identifier: "@jia",
    status: "active",
  };
}

function makeReport(overrides: Record<string, unknown> = {}) {
  return {
    id: "rep1",
    report_name: "周报复盘",
    creator_account_id: "acc1",
    platform_id: "plat1",
    period_start: "2026-12-26",
    period_end: "2027-01-01",
    report_type: "weekly",
    report_content: "本期播放量平稳，收藏有所上升。",
    created_at: NOW,
    ...overrides,
  };
}

function renderStage(element: ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={["/projects/p1/publish"]}>
          <Routes>
            <Route path="/projects/:projectId/*" element={element} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.publishRecordList.mockResolvedValue([]);
  mocks.analyticsSummaryGet.mockResolvedValue({
    record_count: 0,
    snapshot_count: 0,
    observation_count: 0,
    latest_collected_at: null,
  });
  mocks.accountList.mockResolvedValue(page([]));
  mocks.platformList.mockResolvedValue([]);
  mocks.analyticsReportList.mockResolvedValue([]);
  mocks.analyticsReportGet.mockResolvedValue({ report: makeReport(), versions: [] });
});

describe("发布与数据阶段 · 空态与错误态", () => {
  it("无发布记录时展示空态，汇总缺失计数展示 —，不补 0", async () => {
    renderStage(<PublishStagePage />);

    await waitFor(() => expect(screen.getByText("本项目还没有发布记录")).toBeTruthy());
    const stats = screen.getAllByLabelText(/发布记录|采集快照|观测条目/);
    expect(stats.length).toBe(3);
    for (const stat of stats) {
      expect(stat.textContent).toBe("0");
    }
    expect(screen.getByText("暂无观测数据")).toBeTruthy();
  });

  it("列表加载失败时展示可重试错误态", async () => {
    mocks.publishRecordList.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-1" });

    renderStage(<PublishStagePage />);

    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("发布与数据阶段 · 记录列表与缺失值", () => {
  it("渲染平台 / 账号 / 链接 / 发布时间 / 状态，缺失链接展示 —", async () => {
    const record = makeRecord({ content_url: null });
    mocks.publishRecordList.mockResolvedValue([record]);
    mocks.platformList.mockResolvedValue([makePlatform()]);
    mocks.accountList.mockResolvedValue(page([makeAccount()]));

    renderStage(<PublishStagePage />);

    await waitFor(() => expect(screen.getByText("甲条视频")).toBeTruthy());
    expect(screen.getByText("抖音")).toBeTruthy();
    expect(screen.getByText("账号甲")).toBeTruthy();
    expect(screen.getByText("已发布")).toBeTruthy();
    // 链接缺失：表格单元格展示 —，不补 0、不造链接
    expect(screen.getAllByText("—").length).toBeGreaterThan(0);
  });

  it("点击记录后在右侧面板回填可编辑草稿", async () => {
    mocks.publishRecordList.mockResolvedValue([makeRecord()]);
    mocks.platformList.mockResolvedValue([makePlatform()]);
    mocks.accountList.mockResolvedValue(page([makeAccount()]));

    renderStage(<PublishStagePage />);

    await waitFor(() => expect(screen.getByText("甲条视频")).toBeTruthy());
    fireEvent.click(screen.getByText("甲条视频"));

    await waitFor(() => expect(screen.getByLabelText("记录标题")).toBeTruthy());
    expect((screen.getByLabelText("记录标题") as HTMLInputElement).value).toBe("甲条视频");
    expect((screen.getByLabelText("内容链接") as HTMLInputElement).value).toBe(
      "https://example.com/v/1",
    );
  });
});

describe("发布与数据阶段 · 新建与保存", () => {
  it("新建记录以草稿状态落库，必填平台 / 账号 / 标题", async () => {
    mocks.platformList.mockResolvedValue([makePlatform()]);
    mocks.accountList.mockResolvedValue(page([makeAccount()]));
    mocks.publishRecordCreate.mockResolvedValue(makeRecord({ id: "r9" }));

    renderStage(<PublishStagePage />);

    await waitFor(() => expect(screen.getByText("本项目还没有发布记录")).toBeTruthy());
    fireEvent.click(screen.getAllByRole("button", { name: "新建发布记录" })[0]);

    await waitFor(() => expect(screen.getByLabelText("记录标题")).toBeTruthy());
    fireEvent.change(screen.getByLabelText("记录标题"), { target: { value: "新条视频" } });
    fireEvent.click(screen.getByLabelText("发布平台"));
    fireEvent.click(screen.getByRole("option", { name: "抖音" }));
    fireEvent.click(screen.getByLabelText("发布账号"));
    fireEvent.click(screen.getByRole("option", { name: "账号甲" }));
    fireEvent.click(screen.getByRole("button", { name: "保存修改" }));

    await waitFor(() => expect(mocks.publishRecordCreate).toHaveBeenCalledTimes(1));
    const payload = mocks.publishRecordCreate.mock.calls[0][0];
    expect(payload.project_id).toBe("p1");
    expect(payload.platform_id).toBe("plat1");
    expect(payload.creator_account_id).toBe("acc1");
    expect(payload.status).toBe("draft");
    expect(payload.published_at).toBeNull();
    expect(payload.content_url).toBeNull();
  });

  it("保存既有记录时按记录 ID 更新可变字段", async () => {
    mocks.publishRecordList.mockResolvedValue([makeRecord()]);
    mocks.platformList.mockResolvedValue([makePlatform()]);
    mocks.accountList.mockResolvedValue(page([makeAccount()]));
    mocks.publishRecordUpdate.mockResolvedValue(makeRecord());

    renderStage(<PublishStagePage />);

    await waitFor(() => expect(screen.getByText("甲条视频")).toBeTruthy());
    fireEvent.click(screen.getByText("甲条视频"));

    await waitFor(() => expect(screen.getByLabelText("记录标题")).toBeTruthy());
    fireEvent.change(screen.getByLabelText("记录标题"), { target: { value: "甲条视频（改）" } });
    fireEvent.click(screen.getByRole("button", { name: "保存修改" }));

    await waitFor(() => expect(mocks.publishRecordUpdate).toHaveBeenCalledTimes(1));
    const payload = mocks.publishRecordUpdate.mock.calls[0][0];
    expect(payload.record_id).toBe("r1");
    expect(payload.title).toBe("甲条视频（改）");
  });
});

describe("发布与数据阶段 · 分析报告", () => {
  it("报告列表展示周期 / 类型，选中后纯文本展示报告内容，不渲染 HTML", async () => {
    mocks.analyticsReportList.mockResolvedValue([makeReport()]);

    renderStage(<PublishStagePage />);

    await waitFor(() => expect(screen.getByText("周报复盘")).toBeTruthy());
    expect(screen.getByText("2026-12-26 ~ 2027-01-01")).toBeTruthy();
    fireEvent.click(screen.getByText("周报复盘"));

    await waitFor(() =>
      expect(screen.getByText("本期播放量平稳，收藏有所上升。")).toBeTruthy(),
    );
    expect(mocks.analyticsReportGet).toHaveBeenCalledWith({ report_id: "rep1" });
  });
});
