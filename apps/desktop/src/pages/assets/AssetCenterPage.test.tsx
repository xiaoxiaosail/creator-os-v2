/**
 * 素材中心页面测试（W5-03、docs/18 §2.2 `/assets`、docs/19 §4.2）：
 * 空态、网格 / 列表切换、类型筛选、详情抽屉、导入任务重试 / 取消、错误态重试、导入对话框提交。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  AssetLocationDto,
  AssetDto,
  ImportJobDto,
  StorageRootDto,
  TagDto,
} from "../../ipc/bindings";
import { AssetCenterPage } from "./AssetCenterPage";

const mocks = vi.hoisted(() => ({
  assetList: vi.fn(),
  assetGet: vi.fn(),
  assetLocationList: vi.fn(),
  assetReferences: vi.fn(),
  tagList: vi.fn(),
  storageRootList: vi.fn(),
  assetImportList: vi.fn(),
  assetImportRetry: vi.fn(),
  assetImportCancel: vi.fn(),
  assetImportStart: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

function page<T>(items: T[]) {
  return { items, total: items.length, page: 1, page_size: 20 };
}

function makeAsset(overrides: Partial<AssetDto> = {}): AssetDto {
  return {
    id: "a1",
    file_name: "hash-a1.mp4",
    original_file_name: "开场镜头.mp4",
    file_extension: "mp4",
    mime_type: "video/mp4",
    file_size: 1024 * 1024 * 12,
    sha256: "sha-a1",
    media_type: "video",
    duration_ms: 15_000,
    width: 1920,
    height: 1080,
    storage_status: "online",
    archived_at: null,
    created_at: "2027-01-01T08:00:00Z",
    updated_at: "2027-01-01T09:00:00Z",
    ...overrides,
  };
}

function makeTag(overrides: Partial<TagDto> = {}): TagDto {
  return {
    id: "t1",
    tag_code: "site",
    tag_name: "工地",
    tag_category: null,
    description: null,
    status: "active",
    created_at: "2027-01-01T07:00:00Z",
    updated_at: "2027-01-01T07:00:00Z",
    ...overrides,
  };
}

function makeRoot(overrides: Partial<StorageRootDto> = {}): StorageRootDto {
  return {
    id: "r1",
    storage_name: "本机素材盘",
    storage_type: "local",
    root_path: "D:/assets",
    priority: 1,
    status: "online",
    last_checked_at: "2027-01-01T09:00:00Z",
    last_error: null,
    capabilities_json: null,
    is_default: true,
    created_at: "2027-01-01T07:00:00Z",
    updated_at: "2027-01-01T07:00:00Z",
    ...overrides,
  };
}

function makeImportJob(overrides: Partial<ImportJobDto> = {}): ImportJobDto {
  return {
    id: "j1",
    source_path: "D:/incoming/clip.mp4",
    target_storage_id: "r1",
    asset_id: null,
    status: "pending",
    progress: 0,
    original_file_name: "clip.mp4",
    file_name: null,
    file_extension: "mp4",
    mime_type: "video/mp4",
    file_size: null,
    sha256: null,
    media_type: "video",
    thumbnail_relative_path: null,
    thumbnail_status: null,
    error_message: null,
    error_code: null,
    attempt_count: 1,
    created_at: "2027-01-01T08:30:00Z",
    completed_at: null,
    updated_at: "2027-01-01T08:30:00Z",
    ...overrides,
  };
}

const makeLocation = (overrides: Partial<AssetLocationDto> = {}): AssetLocationDto => ({
  id: "l1",
  asset_id: "a1",
  storage_root_id: "r1",
  relative_path: "2027/01/clip.mp4",
  availability_status: "available",
  last_checked_at: "2027-01-01T09:00:00Z",
  created_at: "2027-01-01T08:00:00Z",
  ...overrides,
});

function renderPage(initialEntry = "/assets") {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[initialEntry]}>
        <Routes>
          <Route path="/assets" element={<AssetCenterPage />} />
          <Route path="/assets/:assetId" element={<AssetCenterPage />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.assetList.mockResolvedValue(page([]));
  mocks.assetGet.mockResolvedValue({ tags: [], ...makeAsset() });
  mocks.assetLocationList.mockResolvedValue([makeLocation()]);
  mocks.assetReferences.mockResolvedValue({ project_count: 2, shot_count: 3 });
  mocks.tagList.mockResolvedValue([makeTag()]);
  mocks.storageRootList.mockResolvedValue(page([makeRoot()]));
  mocks.assetImportList.mockResolvedValue(page([]));
  mocks.assetImportRetry.mockResolvedValue(makeImportJob());
  mocks.assetImportCancel.mockResolvedValue(makeImportJob({ status: "cancelled" }));
  mocks.assetImportStart.mockResolvedValue(makeImportJob({ status: "completed" }));
});

describe("素材中心（W5-03）", () => {
  it("空库渲染标题与空态，不填充假数据", async () => {
    renderPage();
    expect(await screen.findByRole("heading", { name: "素材中心" })).toBeTruthy();
    expect(await screen.findByText("暂无素材")).toBeTruthy();
    expect(screen.getAllByRole("button", { name: /导入素材/ }).length).toBeGreaterThan(0);
    expect(mocks.assetList).toHaveBeenCalledTimes(1);
  });

  it("网格展示素材名称 / 类型 / 大小 / 状态，点击卡片打开详情抽屉", async () => {
    mocks.assetList.mockResolvedValue(page([makeAsset(), makeAsset({ id: "a2", original_file_name: "夜景镜头.mp4", media_type: "image" })]));

    renderPage();
    expect(await screen.findByText("开场镜头.mp4")).toBeTruthy();
    expect(screen.getByText("夜景镜头.mp4")).toBeTruthy();
    expect(screen.getAllByText("在线").length).toBe(2);

    fireEvent.click(screen.getByText("开场镜头.mp4"));
    await waitFor(() => expect(mocks.assetGet).toHaveBeenCalledWith({ id: "a1" }));
    expect(await screen.findByText("基础信息")).toBeTruthy();
    expect(screen.getByText("12.0 MB")).toBeTruthy();
    expect(screen.getByText("关联项目")).toBeTruthy();
  });

  it("网格 / 列表视图切换，列表以表格渲染", async () => {
    mocks.assetList.mockResolvedValue(page([makeAsset()]));
    renderPage();
    await screen.findByText("开场镜头.mp4");

    fireEvent.click(screen.getByRole("button", { name: "列表" }));
    await waitFor(() => expect(screen.getByRole("table")).toBeTruthy());
    expect(screen.getByRole("columnheader", { name: "名称" })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "网格" }));
    await waitFor(() => expect(screen.queryByRole("table")).toBeNull());
  });

  it("类型筛选把 media_type 透传给素材列表命令", async () => {
    renderPage();
    await screen.findByText("暂无素材");

    fireEvent.click(screen.getByLabelText("按媒体类型筛选"));
    fireEvent.click(screen.getByRole("option", { name: "图片" }));

    await waitFor(() => {
      const lastCall = mocks.assetList.mock.calls.at(-1)?.[0];
      expect(lastCall.media_type).toBe("image");
    });
  });

  it("导入任务面板：失败任务可重试，进行中任务可取消", async () => {
    mocks.assetImportList.mockResolvedValue(
      page([
        makeImportJob({ id: "j-fail", status: "failed", error_message: "复制失败：目标磁盘不可写", original_file_name: "失败文件.mp4" }),
        makeImportJob({ id: "j-run", status: "copying", progress: 40, original_file_name: "进行中.mp4" }),
      ]),
    );

    renderPage();
    await screen.findByText("暂无素材");
    fireEvent.click(screen.getByRole("button", { name: "导入任务" }));

    expect(await screen.findByText("失败文件.mp4")).toBeTruthy();
    expect(screen.getByText("进行中.mp4")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "重试导入" }));
    await waitFor(() => expect(mocks.assetImportRetry).toHaveBeenCalledWith({ id: "j-fail" }));

    fireEvent.click(screen.getByRole("button", { name: "取消任务" }));
    await waitFor(() => expect(mocks.assetImportCancel).toHaveBeenCalledWith({ id: "j-run" }));
  });

  it("列表失败展示错误态并可重试", async () => {
    let shouldFail = true;
    mocks.assetList.mockImplementation(() => {
      if (shouldFail) {
        return Promise.reject({ code: "DB_BUSY", message: "数据库繁忙，请稍后重试", trace_id: "trace-1" });
      }
      return Promise.resolve(page([makeAsset()]));
    });

    renderPage();
    expect(await screen.findByText("数据库繁忙，请稍后重试")).toBeTruthy();
    shouldFail = false;
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(await screen.findByText("开场镜头.mp4")).toBeTruthy();
  });

  it("导入对话框：选择存储根并填写路径后提交 asset_import_start", async () => {
    renderPage();
    await screen.findByText("暂无素材");

    fireEvent.click(screen.getAllByRole("button", { name: /导入素材/ })[0]);
    expect(await screen.findByLabelText("源文件路径")).toBeTruthy();

    fireEvent.change(screen.getByLabelText("源文件路径"), { target: { value: "D:/incoming/new-clip.mp4" } });
    fireEvent.click(screen.getByRole("button", { name: "开始导入" }));

    await waitFor(() =>
      expect(mocks.assetImportStart).toHaveBeenCalledWith({
        target_storage_id: "r1",
        source_path: "D:/incoming/new-clip.mp4",
        media_type: null,
      }),
    );
  });
});
