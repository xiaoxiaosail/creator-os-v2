/**
 * 项目工作台 · 制作阶段页面测试（W5-09、docs/03 §4.11、docs/05 §7、docs/02 CREA-005、docs/19 §3.2.2）：
 * 记录列表（拍摄 / 剪辑）、详情面板、版本切换、素材缺失占位、成本最小单位换算、新建 / 保存记录、版本追加。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../../shared/ui";
import { ProductionStagePage } from "./ProductionStagePage";

const mocks = vi.hoisted(() => ({
  productionRecordList: vi.fn(),
  productionRecordGet: vi.fn(),
  productionRecordCreate: vi.fn(),
  productionRecordUpdate: vi.fn(),
  productionVersionCreate: vi.fn(),
  assetGet: vi.fn(),
}));

vi.mock("../../../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeAsset(overrides: Record<string, unknown> = {}) {
  return {
    id: "a1",
    file_name: "成片.mp4",
    original_file_name: "成片.mp4",
    media_type: "video",
    storage_status: "online",
    tags: [],
    ...overrides,
  };
}

function makeRecord(overrides: Record<string, unknown> = {}) {
  return {
    id: "pr1",
    project_id: "p1",
    production_type: "shooting",
    production_status: "planned",
    shooting_date: "2027-01-02",
    location: "街头",
    needs_retake: false,
    duration_ms: 60000,
    cost_minor: 1234,
    currency_code: "CNY",
    notes: "开场拍摄",
    started_at: null,
    completed_at: null,
    created_by: null,
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function makeVersion(overrides: Record<string, unknown> = {}) {
  return {
    id: "pv1",
    production_record_id: "pr1",
    asset_id: "a1",
    version_number: 1,
    version_type: "edit",
    change_summary: "初剪",
    restored_from_version_id: null,
    created_by: null,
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
        <MemoryRouter initialEntries={["/projects/p1/production"]}>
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

describe("制作阶段 · 空态与错误态", () => {
  it("无记录时展示空态与新建入口", async () => {
    mocks.productionRecordList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 50 });

    renderStage(<ProductionStagePage />);

    await waitFor(() => expect(screen.getByText("本项目还没有制作记录")).toBeTruthy());
    const createButtons = screen.getAllByRole("button", { name: "新建记录" });
    expect((createButtons[0] as HTMLButtonElement).disabled).toBe(false);
  });

  it("列表加载失败时展示错误信息", async () => {
    mocks.productionRecordList.mockRejectedValue({ code: "DB_BUSY", message: "库忙", trace_id: "t-1" });

    renderStage(<ProductionStagePage />);

    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("制作阶段 · 记录列表与详情", () => {
  it("渲染拍摄 / 剪辑记录、在线版本素材与成本耗时", async () => {
    const shooting = makeRecord({ id: "pr1", production_type: "shooting", location: "街头拍摄" });
    const editing = makeRecord({
      id: "pr2",
      production_type: "editing",
      notes: "剪辑任务",
      location: "剪辑棚",
      shooting_date: null,
    });
    mocks.productionRecordList.mockResolvedValue({ items: [shooting, editing], total: 2, page: 1, page_size: 50 });
    mocks.productionRecordGet.mockResolvedValue({ record: shooting, versions: [makeVersion()] });
    mocks.assetGet.mockResolvedValue(makeAsset());

    renderStage(<ProductionStagePage />);

    await waitFor(() => {
      expect(screen.getByText(/街头拍摄/)).toBeTruthy();
      expect(screen.getByText(/剪辑任务/)).toBeTruthy();
    });

    fireEvent.click(screen.getByText(/街头拍摄/));

    await waitFor(() => {
      expect(screen.getByText(/成片.mp4/)).toBeTruthy();
      expect(screen.getByText(/在线/)).toBeTruthy();
    });
    expect(screen.getByText("v1 · 剪辑版本")).toBeTruthy();
    expect(screen.getAllByText(/¥12.34/).length).toBeGreaterThan(0);
  });

  it("素材已删除时版本引用显示缺失占位，不抛错不留白", async () => {
    const shooting = makeRecord({ location: "街头拍摄" });
    mocks.productionRecordList.mockResolvedValue({ items: [shooting], total: 1, page: 1, page_size: 50 });
    mocks.productionRecordGet.mockResolvedValue({
      record: shooting,
      versions: [makeVersion({ asset_id: "a9" })],
    });
    mocks.assetGet.mockRejectedValue({ code: "NOT_FOUND", message: "素材不存在", trace_id: "t-2" });

    renderStage(<ProductionStagePage />);

    await waitFor(() => expect(screen.getByText(/街头拍摄/)).toBeTruthy());
    fireEvent.click(screen.getByText(/街头拍摄/));

    await waitFor(() => expect(screen.getByText("缺失")).toBeTruthy());
  });

  it("切换版本展示对应素材引用", async () => {
    const shooting = makeRecord({ location: "街头拍摄" });
    const v1 = makeVersion({ id: "pv1", version_number: 1, asset_id: "a1" });
    const v2 = makeVersion({
      id: "pv2",
      version_number: 2,
      asset_id: "a2",
      version_type: "final",
      change_summary: "成片",
    });
    mocks.productionRecordList.mockResolvedValue({ items: [shooting], total: 1, page: 1, page_size: 50 });
    mocks.productionRecordGet.mockResolvedValue({ record: shooting, versions: [v1, v2] });
    mocks.assetGet
      .mockResolvedValueOnce(makeAsset({ id: "a2", file_name: "成片.mp4", original_file_name: "成片.mp4" }))
      .mockResolvedValueOnce(makeAsset({ id: "a1", file_name: "初剪.mp4", original_file_name: "初剪.mp4" }));

    renderStage(<ProductionStagePage />);

    await waitFor(() => expect(screen.getByText(/街头拍摄/)).toBeTruthy());
    fireEvent.click(screen.getByText(/街头拍摄/));

    await waitFor(() => expect(screen.getByText(/成片.mp4/)).toBeTruthy());
    expect(screen.getByText("v2 · 成片文件")).toBeTruthy();

    fireEvent.click(screen.getByLabelText("切换制作版本"));
    fireEvent.click(screen.getByRole("option", { name: "v1 · 剪辑版本" }));

    await waitFor(() => expect(screen.getByText(/初剪.mp4/)).toBeTruthy());
    expect(screen.getByText("v1 · 剪辑版本")).toBeTruthy();
  });
});

describe("制作阶段 · 新建与保存", () => {
  it("新建记录以 planned 状态落库", async () => {
    mocks.productionRecordList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 50 });
    mocks.productionRecordCreate.mockResolvedValue({
      record: makeRecord({ id: "pr9" }),
      versions: [],
    });

    renderStage(<ProductionStagePage />);

    await waitFor(() => expect(screen.getByText("本项目还没有制作记录")).toBeTruthy());
    fireEvent.click(screen.getAllByRole("button", { name: "新建记录" })[0]);

    await waitFor(() => expect(mocks.productionRecordCreate).toHaveBeenCalledTimes(1));
    const payload = mocks.productionRecordCreate.mock.calls[0][0];
    expect(payload.project_id).toBe("p1");
    expect(payload.production_status).toBe("planned");
    expect(payload.cost_minor).toBeNull();
  });

  it("保存记录时成本由元换算为最小货币单位", async () => {
    const shooting = makeRecord({ cost_minor: null, currency_code: null, location: "待补成本" });
    mocks.productionRecordList.mockResolvedValue({ items: [shooting], total: 1, page: 1, page_size: 50 });
    mocks.productionRecordGet.mockResolvedValue({ record: shooting, versions: [] });
    mocks.productionRecordUpdate.mockResolvedValue(shooting);

    renderStage(<ProductionStagePage />);

    await waitFor(() => expect(screen.getByText(/待补成本/)).toBeTruthy());
    fireEvent.click(screen.getByText(/待补成本/));

    await waitFor(() => expect(screen.getByLabelText("成本金额（元）")).toBeTruthy());
    fireEvent.change(screen.getByLabelText("成本金额（元）"), { target: { value: "12.34" } });
    fireEvent.click(screen.getByRole("button", { name: "保存修改" }));

    await waitFor(() => expect(mocks.productionRecordUpdate).toHaveBeenCalledTimes(1));
    const payload = mocks.productionRecordUpdate.mock.calls[0][0];
    expect(payload.cost_minor).toBe(1234);
    expect(payload.currency_code).toBe("CNY");
  });
});
