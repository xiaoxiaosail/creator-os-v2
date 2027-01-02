/**
 * 项目评分阶段页面测试（W7-01、docs/03 §4.9、docs/13 §5）：
 * 运行列表 / 空态 / 错误态 / 详情抽屉 / 缺失总分显示 — / 人工复评生成新 run（不覆盖原记录）/ 两次对比。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../../shared/ui";
import type { ScoringRunDetailDto, ScoringRunDto } from "../../../../features/scoring/scoring-data";
import { ScoringStagePage } from "./ScoringStagePage";

const mocks = vi.hoisted(() => ({
  scoringRunList: vi.fn(),
  scoringRunGet: vi.fn(),
  scoringRunCreate: vi.fn(),
  scoringRunCompare: vi.fn(),
}));

vi.mock("../../../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeRun(overrides: Partial<ScoringRunDto> = {}): ScoringRunDto {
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

function makeDetail(overrides: Partial<ScoringRunDetailDto> = {}): ScoringRunDetailDto {
  return {
    run: makeRun(),
    items: [
      {
        id: "item1",
        dimension_id: "dim-hook",
        score: 90,
        weight: 0.5,
        weighted_score: 45,
        explanation: "开场吸引力强",
        confidence_level: "high",
        improvement_suggestion: null,
      },
      {
        id: "item2",
        dimension_id: "dim-value",
        score: null,
        weight: 0.5,
        weighted_score: null,
        explanation: null,
        confidence_level: null,
        improvement_suggestion: "补充受众价值说明",
      },
    ],
    links: [
      { id: "link1", scoring_item_id: "item1", evidence_id: "ev1", relevance_note: "选题数据来源" },
    ],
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
        <MemoryRouter initialEntries={["/projects/p1/scoring"]}>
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
});

describe("评分阶段 · 空态与错误态", () => {
  it("无评分记录时展示空态", async () => {
    mocks.scoringRunList.mockResolvedValue([]);
    renderStage(<ScoringStagePage />);
    await waitFor(() => expect(screen.getByText("本项目还没有评分记录")).toBeTruthy());
  });

  it("列表加载失败时展示错误信息与错误码", async () => {
    mocks.scoringRunList.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-1" });
    renderStage(<ScoringStagePage />);
    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("评分阶段 · 列表与详情", () => {
  it("渲染评分运行；缺失总分显示 —，不填 0", async () => {
    const missing = makeRun({ id: "run2", total_score: null, evaluation_status: "partial" });
    mocks.scoringRunList.mockResolvedValue([makeRun(), missing]);
    renderStage(<ScoringStagePage />);

    await waitFor(() => expect(screen.getByText("86.5")).toBeTruthy());
    expect(screen.getByText("部分完成")).toBeTruthy();
    const missingCells = screen.getAllByText("—");
    expect(missingCells.length).toBeGreaterThan(0);
  });

  it("点击运行打开详情抽屉：维度明细、证据关联与缺失维度 —", async () => {
    mocks.scoringRunList.mockResolvedValue([makeRun()]);
    mocks.scoringRunGet.mockResolvedValue(makeDetail());
    renderStage(<ScoringStagePage />);

    await waitFor(() => screen.getByText("86.5"));
    fireEvent.click(screen.getByText("86.5"));

    await waitFor(() => expect(mocks.scoringRunGet).toHaveBeenCalledWith({ run_id: "run1" }));
    await waitFor(() => expect(screen.getAllByText("dim-hook").length).toBeGreaterThan(0));
    expect(screen.getByText("理由：开场吸引力强")).toBeTruthy();
    expect(screen.getByText("证据 ev1")).toBeTruthy();
    expect(screen.getByText("改进建议：补充受众价值说明")).toBeTruthy();
  });
});

describe("评分阶段 · 人工复评", () => {
  it("基于来源运行创建新的人工评分，原记录保留不覆盖", async () => {
    mocks.scoringRunList.mockResolvedValue([makeRun()]);
    mocks.scoringRunGet.mockResolvedValue(makeDetail());
    mocks.scoringRunCreate.mockResolvedValue(makeRun({ id: "run3", source_run_id: "run1" }));
    renderStage(<ScoringStagePage />);

    await waitFor(() => screen.getByText("86.5"));
    fireEvent.click(screen.getByText("86.5"));
    await waitFor(() => expect(screen.getAllByText("dim-hook").length).toBeGreaterThan(0));

    fireEvent.click(await screen.findByRole("button", { name: "人工复评" }));
    await waitFor(() => screen.getByText("创建人工复评"));
    fireEvent.click(screen.getByRole("button", { name: "创建人工复评" }));

    await waitFor(() => expect(mocks.scoringRunCreate).toHaveBeenCalledTimes(1));
    const payload = mocks.scoringRunCreate.mock.calls[0][0];
    expect(payload.source_run_id).toBe("run1");
    expect(payload.scoring_method).toBe("rubric_manual");
    expect(payload.project_id).toBe("p1");
    expect(payload.model_version_id).toBe("mv1");
    await waitFor(() => expect(screen.getByText("已生成新的人工复评记录，原评分保留")).toBeTruthy());
  });
});

describe("评分阶段 · 对比", () => {
  it("选择两条运行后调用对比命令", async () => {
    const second = makeRun({ id: "run2", target_id: "t2", total_score: 72 });
    mocks.scoringRunList.mockResolvedValue([makeRun(), second]);
    mocks.scoringRunCompare.mockResolvedValue({
      left: makeDetail(),
      right: makeDetail({ run: second }),
    });
    renderStage(<ScoringStagePage />);

    await waitFor(() => screen.getByText("72"));
    fireEvent.click(screen.getByLabelText("选择对比评分 A"));
    fireEvent.click(screen.getAllByRole("option", { name: /选题 ·/ })[0]);
    fireEvent.click(screen.getByLabelText("选择对比评分 B"));
    fireEvent.click(screen.getAllByRole("option", { name: /选题 ·/ })[1]);
    fireEvent.click(screen.getByRole("button", { name: "对比所选" }));

    await waitFor(() => expect(mocks.scoringRunCompare).toHaveBeenCalledTimes(1));
    expect(mocks.scoringRunCompare.mock.calls[0][0]).toEqual({
      left_run_id: "run1",
      right_run_id: "run2",
    });
  });
});
