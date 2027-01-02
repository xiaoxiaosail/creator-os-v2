/**
 * 预测中心页面测试（W7-02、docs/18 §2.2、docs/03 §5.7、docs/14）：
 * 模型目录列表 / 错误态 / 页签切换；预测记录需选择项目后加载，未选择不伪造跨项目数据。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../shared/ui";
import { PredictionCenterPage } from "./PredictionCenterPage";

const mocks = vi.hoisted(() => ({
  predictionModelList: vi.fn(),
  projectList: vi.fn(),
  predictionRunList: vi.fn(),
  predictionRunGet: vi.fn(),
  predictionErrorList: vi.fn(),
  predictionRunCompare: vi.fn(),
}));

vi.mock("../../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeModel(overrides: Record<string, unknown> = {}) {
  return {
    model: {
      id: "m1",
      model_name: "通用播放预测模型",
      model_code: "play-v1",
      platform_id: "douyin",
      model_type: "statistical_regression",
      description: "基于历史表现估计播放与互动区间",
      status: "enabled",
      created_at: NOW,
    },
    versions: [
      {
        id: "mv1",
        prediction_model_id: "m1",
        version_number: 2,
        algorithm_type: "statistical_regression",
        feature_schema_version: "v1",
        model_parameters_json: null,
        training_data_period: "2026-10~2026-12",
        validation_method: "holdout",
        version_status: "enabled",
        created_at: NOW,
      },
    ],
    ...overrides,
  };
}

function makeRun(overrides: Record<string, unknown> = {}) {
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

function renderCenter(element: ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={["/predictions"]}>
          <Routes>
            <Route path="/predictions" element={element} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

describe("预测中心 · 模型目录", () => {
  it("默认页签渲染模型名称、类型与版本状态", async () => {
    mocks.predictionModelList.mockResolvedValue([makeModel()]);
    renderCenter(<PredictionCenterPage />);

    await waitFor(() => expect(screen.getByText("通用播放预测模型")).toBeTruthy());
    expect(screen.getByText("statistical_regression")).toBeTruthy();
    expect(screen.getByText("已启用")).toBeTruthy();
    expect(screen.getByText("v2")).toBeTruthy();
  });

  it("模型加载失败时展示错误信息与错误码", async () => {
    mocks.predictionModelList.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-1" });
    renderCenter(<PredictionCenterPage />);
    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("预测中心 · 预测记录", () => {
  it("未选择项目时展示引导空态，不拉取跨项目记录", async () => {
    mocks.projectList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 100 });
    renderCenter(<PredictionCenterPage />);

    fireEvent.click(screen.getByRole("tab", { name: "预测记录" }));
    await waitFor(() => expect(screen.getByText("选择项目后查看预测记录")).toBeTruthy());
    expect(mocks.predictionRunList).not.toHaveBeenCalled();
  });

  it("选择项目后加载该项目预测运行", async () => {
    mocks.projectList.mockResolvedValue({
      items: [{ id: "p1", project_name: "项目甲" }],
      total: 1,
      page: 1,
      page_size: 100,
    });
    mocks.predictionRunList.mockResolvedValue([makeRun()]);
    mocks.predictionRunGet.mockResolvedValue({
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
    });
    mocks.predictionErrorList.mockResolvedValue([]);
    renderCenter(<PredictionCenterPage />);

    fireEvent.click(screen.getByRole("tab", { name: "预测记录" }));
    await waitFor(() => screen.getByLabelText("按项目筛选预测记录"));
    fireEvent.click(screen.getByLabelText("按项目筛选预测记录"));
    fireEvent.click(await screen.findByRole("option", { name: "项目甲" }));

    await waitFor(() =>
      expect(mocks.predictionRunList).toHaveBeenCalledWith({
        project_id: "p1",
        target_type: null,
        target_id: null,
      }),
    );
    await waitFor(() => expect(screen.getByText("7d")).toBeTruthy());
  });
});
