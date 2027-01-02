/**
 * 运营分析中心页面测试（W7-03、docs/18 `/operations`、docs/03 §5.8、docs/17 §5.4）：
 * 概览计数、页签切换、记录明细、转化空态、复盘报告详情；命令均为 mock，不访问真实 IPC。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../shared/ui";
import { AnalyticsCenterPage } from "./AnalyticsCenterPage";

const mocks = vi.hoisted(() => ({
  analyticsSummaryGet: vi.fn(),
  publishRecordList: vi.fn(),
  analyticsReportList: vi.fn(),
  analyticsReportGet: vi.fn(),
  projectList: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeRecord(overrides: Record<string, unknown> = {}) {
  return {
    id: "r1",
    project_id: "p1",
    platform_id: "douyin",
    creator_account_id: "acc-1",
    title: "记录一",
    caption: "文案一",
    cover_asset_id: null,
    published_at: NOW,
    platform_content_id: null,
    content_url: null,
    publish_status: "published",
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function makeReport(overrides: Record<string, unknown> = {}) {
  return {
    id: "rep1",
    report_name: "1 月复盘报告",
    creator_account_id: "acc-1",
    platform_id: "douyin",
    period_start: "2027-01-01",
    period_end: "2027-01-31",
    report_type: "review",
    report_content: "复盘要点",
    created_at: NOW,
    ...overrides,
  };
}

function renderCenter(element: ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={["/operations"]}>
          <Routes>
            <Route path="/operations" element={element} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.projectList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 100 });
  mocks.analyticsSummaryGet.mockResolvedValue({
    record_count: 3,
    snapshot_count: 2,
    observation_count: 7,
    latest_collected_at: NOW,
  });
  mocks.publishRecordList.mockResolvedValue([makeRecord(), makeRecord({ id: "r2", title: "记录二" })]);
  mocks.analyticsReportList.mockResolvedValue([makeReport()]);
  mocks.analyticsReportGet.mockResolvedValue({
    report: makeReport(),
    versions: [{ id: "v1", report_id: "rep1", version_number: 1, content: "首版", created_at: NOW }],
  });
});

describe("运营分析 · 概览", () => {
  it("渲染概览标题与汇总计数来源脚注", async () => {
    renderCenter(<AnalyticsCenterPage />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "运营分析" })).toBeTruthy());
    await waitFor(() => expect(screen.getByText("运营概览计数")).toBeTruthy());
    expect(screen.getByText(/analytics_summary_get/)).toBeTruthy();
  });

  it("汇总加载失败时展示错误态与错误码", async () => {
    mocks.analyticsSummaryGet.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-1" });
    renderCenter(<AnalyticsCenterPage />);
    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("运营分析 · 内容表现", () => {
  it("切换页签后展示发布记录明细", async () => {
    renderCenter(<AnalyticsCenterPage />);
    fireEvent.click(screen.getByRole("tab", { name: "内容表现" }));
    await waitFor(() => expect(screen.getByText("记录一")).toBeTruthy());
    expect(screen.getByText("记录二")).toBeTruthy();
  });

  it("记录加载失败时展示可重试错误态", async () => {
    mocks.publishRecordList.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-2" });
    renderCenter(<AnalyticsCenterPage />);
    fireEvent.click(screen.getByRole("tab", { name: "内容表现" }));
    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("运营分析 · 转化分析", () => {
  it("观测指标未开放时展示显式空态，不伪造漏斗", async () => {
    renderCenter(<AnalyticsCenterPage />);
    fireEvent.click(screen.getByRole("tab", { name: "转化分析" }));
    await waitFor(() => expect(screen.getByText("转化指标未采集")).toBeTruthy());
    expect(screen.getByText(/快照归集/)).toBeTruthy();
  });
});

describe("运营分析 · 异常与复盘", () => {
  it("列出复盘报告并可打开详情抽屉", async () => {
    renderCenter(<AnalyticsCenterPage />);
    fireEvent.click(screen.getByRole("tab", { name: "异常与复盘" }));
    await waitFor(() => expect(screen.getByText("1 月复盘报告")).toBeTruthy());
    fireEvent.click(screen.getByText("1 月复盘报告"));
    await waitFor(() => expect(screen.getByText("复盘要点")).toBeTruthy());
    expect(screen.getByText("v1")).toBeTruthy();
  });
});
