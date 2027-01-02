/**
 * 项目预测阶段页面测试（W7-02、docs/03 §4.10、docs/14 §4/§7）：
 * 运行列表 / 空态 / 错误态 / 详情抽屉（三情景结果、区间、置信度未校准标注、特征快照、误差）/ 两次对比。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../../shared/ui";
import type { PredictionRunDetailDto, PredictionRunDto } from "../../../../features/prediction/prediction-data";
import { PredictionStagePage } from "./PredictionStagePage";

const mocks = vi.hoisted(() => ({
  predictionRunList: vi.fn(),
  predictionRunGet: vi.fn(),
  predictionErrorList: vi.fn(),
  predictionRunCompare: vi.fn(),
}));

vi.mock("../../../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeRun(overrides: Partial<PredictionRunDto> = {}): PredictionRunDto {
  return {
    id: "run1",
    project_id: "p1",
    prediction_model_version_id: "mv1",
    target_type: "topic",
    target_id: "t1",
    target_version_id: "tv1",
    prediction_time: NOW,
    prediction_horizon: "7d",
    platform_id: "douyin",
    prediction_status: "completed",
    data_cutoff_at: NOW,
    feature_snapshot_id: "fs1",
    created_at: NOW,
    ...overrides,
  };
}

function makeResult(overrides: Record<string, unknown> = {}) {
  return {
    id: "res1",
    prediction_run_id: "run1",
    metric_code: "play_count",
    predicted_value: 12000,
    lower_bound: 9000,
    upper_bound: 16000,
    confidence_level: 0.72,
    scenario_type: "base",
    probability: null,
    unit: "次",
    created_at: NOW,
    ...overrides,
  };
}

function makeDetail(overrides: Partial<PredictionRunDetailDto> = {}): PredictionRunDetailDto {
  return {
    run: makeRun(),
    snapshot: {
      id: "fs1",
      prediction_run_id: "run1",
      feature_schema_version: "v1",
      feature_values_json: null,
      source_summary_json: "选题与历史表现",
      created_at: NOW,
    },
    results: [makeResult()],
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
        <MemoryRouter initialEntries={["/projects/p1/prediction"]}>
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

describe("预测阶段 · 空态与错误态", () => {
  it("无预测记录时展示空态", async () => {
    mocks.predictionRunList.mockResolvedValue([]);
    renderStage(<PredictionStagePage />);
    await waitFor(() => expect(screen.getByText("本项目还没有预测记录")).toBeTruthy());
  });

  it("列表加载失败时展示错误信息与错误码", async () => {
    mocks.predictionRunList.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-1" });
    renderStage(<PredictionStagePage />);
    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("预测阶段 · 列表与详情", () => {
  it("渲染预测运行；数据不足状态独立标注，不填 0", async () => {
    const insufficient = makeRun({
      id: "run2",
      prediction_status: "insufficient_data",
      prediction_horizon: "24h",
    });
    mocks.predictionRunList.mockResolvedValue([makeRun(), insufficient]);
    renderStage(<PredictionStagePage />);

    await waitFor(() => expect(screen.getByText("7d")).toBeTruthy());
    expect(screen.getByText("24h")).toBeTruthy();
    expect(screen.getByText("数据不足")).toBeTruthy();
  });

  it("点击运行打开详情抽屉：指标结果、区间、置信度与特征快照", async () => {
    mocks.predictionRunList.mockResolvedValue([makeRun()]);
    mocks.predictionRunGet.mockResolvedValue(makeDetail());
    mocks.predictionErrorList.mockResolvedValue([]);
    renderStage(<PredictionStagePage />);

    await waitFor(() => screen.getByText("7d"));
    fireEvent.click(screen.getByText("7d"));

    await waitFor(() => expect(mocks.predictionRunGet).toHaveBeenCalledWith({ run_id: "run1" }));
    await waitFor(() => expect(screen.getByText("play_count")).toBeTruthy());
    expect(screen.getByText("[9000 ~ 16000]")).toBeTruthy();
    expect(screen.getByText("72%")).toBeTruthy();
    expect(screen.getByText(/选题与历史表现/)).toBeTruthy();
    expect(screen.getByText("暂无误差记录")).toBeTruthy();
  });

  it("无校准依据时置信度 / 概率标注未校准，不显示虚假概率", async () => {
    const uncalibrated = makeResult({
      id: "res2",
      metric_code: "interaction_rate",
      confidence_level: null,
      probability: null,
      predicted_value: 0.05,
      lower_bound: null,
      upper_bound: null,
    });
    mocks.predictionRunList.mockResolvedValue([makeRun()]);
    mocks.predictionRunGet.mockResolvedValue(makeDetail({ results: [makeResult(), uncalibrated] }));
    mocks.predictionErrorList.mockResolvedValue([]);
    renderStage(<PredictionStagePage />);

    await waitFor(() => screen.getByText("7d"));
    fireEvent.click(screen.getByText("7d"));

    await waitFor(() => expect(screen.getByText("interaction_rate")).toBeTruthy());
    expect(screen.getAllByText("未校准").length).toBeGreaterThan(0);
  });
});

describe("预测阶段 · 对比", () => {
  it("选择两条运行后调用对比命令", async () => {
    const second = makeRun({ id: "run2", target_id: "t2", prediction_horizon: "24h" });
    mocks.predictionRunList.mockResolvedValue([makeRun(), second]);
    mocks.predictionRunCompare.mockResolvedValue({
      left: makeDetail(),
      right: makeDetail({ run: second }),
    });
    renderStage(<PredictionStagePage />);

    await waitFor(() => screen.getByText("24h"));
    fireEvent.click(screen.getByLabelText("选择对比预测 A"));
    fireEvent.click(screen.getAllByRole("option", { name: /选题 ·/ })[0]);
    fireEvent.click(screen.getByLabelText("选择对比预测 B"));
    fireEvent.click(screen.getAllByRole("option", { name: /选题 ·/ })[1]);
    fireEvent.click(screen.getByRole("button", { name: "对比所选" }));

    await waitFor(() => expect(mocks.predictionRunCompare).toHaveBeenCalledTimes(1));
    expect(mocks.predictionRunCompare.mock.calls[0][0]).toEqual({
      left_run_id: "run1",
      right_run_id: "run2",
    });
  });
});
