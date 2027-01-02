/**
 * 评分中心页面测试（W7-01、docs/18 §2.2、docs/03 §5.6）：
 * 模型目录列表 / 错误态 / 页签切换；评分记录需选择项目后加载，未选择不伪造跨项目数据。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../shared/ui";
import { ScoringCenterPage } from "./ScoringCenterPage";

const mocks = vi.hoisted(() => ({
  scoringModelList: vi.fn(),
  projectList: vi.fn(),
  scoringRunList: vi.fn(),
  scoringRunGet: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeModel(overrides: Record<string, unknown> = {}) {
  return {
    id: "m1",
    model_name: "通用选题模型",
    model_code: "topic-v1",
    model_category: "topic",
    status: "enabled",
    description: "覆盖选题核心维度",
    applicable_scope: "秋季新品",
    created_at: NOW,
    ...overrides,
  };
}

function makeRun(overrides: Record<string, unknown> = {}) {
  return {
    id: "run1",
    project_id: "p1",
    target_type: "topic",
    target_id: "t1",
    target_version_id: "tv1",
    model_version_id: "mv1",
    total_score: 86.5,
    evaluation_status: "completed",
    evidence_coverage: 0.8,
    scoring_method: "ai_assisted",
    scored_by: null,
    source_run_id: null,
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
        <MemoryRouter initialEntries={["/scoring"]}>
          <Routes>
            <Route path="/scoring" element={element} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

describe("评分中心 · 模型目录", () => {
  it("默认页签渲染模型名称、类别与状态", async () => {
    mocks.scoringModelList.mockResolvedValue([makeModel()]);
    renderCenter(<ScoringCenterPage />);

    await waitFor(() => expect(screen.getByText("通用选题模型")).toBeTruthy());
    expect(screen.getByText("选题评分")).toBeTruthy();
    expect(screen.getByText("已启用")).toBeTruthy();
  });

  it("模型加载失败时展示错误信息与错误码", async () => {
    mocks.scoringModelList.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-1" });
    renderCenter(<ScoringCenterPage />);
    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("评分中心 · 评分记录", () => {
  it("未选择项目时展示引导空态，不拉取跨项目记录", async () => {
    mocks.projectList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 100 });
    renderCenter(<ScoringCenterPage />);

    fireEvent.click(screen.getByRole("tab", { name: "评分记录" }));
    await waitFor(() => expect(screen.getByText("选择项目后查看评分记录")).toBeTruthy());
    expect(mocks.scoringRunList).not.toHaveBeenCalled();
  });

  it("选择项目后加载该项目评分运行", async () => {
    mocks.projectList.mockResolvedValue({
      items: [{ id: "p1", project_name: "项目甲" }],
      total: 1,
      page: 1,
      page_size: 100,
    });
    mocks.scoringRunList.mockResolvedValue([makeRun()]);
    mocks.scoringRunGet.mockResolvedValue({
      run: makeRun(),
      items: [],
      links: [],
    });
    renderCenter(<ScoringCenterPage />);

    fireEvent.click(screen.getByRole("tab", { name: "评分记录" }));
    await waitFor(() => screen.getByLabelText("按项目筛选评分记录"));
    fireEvent.click(screen.getByLabelText("按项目筛选评分记录"));
    fireEvent.click(await screen.findByRole("option", { name: "项目甲" }));

    await waitFor(() => expect(mocks.scoringRunList).toHaveBeenCalledWith({
      project_id: "p1",
      target_type: null,
      target_id: null,
    }));
    await waitFor(() => expect(screen.getByText("86.5")).toBeTruthy());
  });
});
