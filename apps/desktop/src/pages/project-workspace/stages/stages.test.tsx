/**
 * 项目工作台 · 选题 / 研究 / 素材阶段页面测试（W5-06、docs/03 §4.3/§4.4/§4.5、docs/18 §3.1、docs/20 §3.1/§3.2）：
 * 项目素材分类与离线 / 缺失状态、研究任务与资料 / 报告入口、选题阶段后端缺口占位。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC。
 */

import type { ReactElement } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../shared/ui";
import { AssetsStagePage } from "./assets/AssetsStagePage";
import { ResearchStagePage } from "./research/ResearchStagePage";
import { TopicsStagePage } from "./topics/TopicsStagePage";

const mocks = vi.hoisted(() => ({
  assetList: vi.fn(),
  storageRootList: vi.fn(),
  researchTaskList: vi.fn(),
  researchSourceList: vi.fn(),
  researchReportList: vi.fn(),
}));

vi.mock("../../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeAsset(overrides: Record<string, unknown> = {}) {
  return {
    id: "a1",
    file_name: "甲.png",
    original_file_name: "甲.png",
    file_extension: "png",
    mime_type: "image/png",
    file_size: 1024,
    sha256: null,
    media_type: "image",
    duration_ms: null,
    width: 800,
    height: 600,
    storage_status: "online",
    archived_at: null,
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function makeTask(overrides: Record<string, unknown> = {}) {
  return {
    id: "t1",
    project_id: "p1",
    title: "研究甲",
    research_question: "问题一",
    objective: null,
    scope: null,
    task_status: "researching",
    revision: 1,
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function makeSource(overrides: Record<string, unknown> = {}) {
  return {
    id: "s1",
    research_task_id: "t1",
    source_type: "web",
    title: "来源一",
    author: "作者甲",
    publisher: null,
    publication_date: null,
    source_url: null,
    doi: null,
    isbn: null,
    document_asset_id: null,
    source_status: null,
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function makeReport(overrides: Record<string, unknown> = {}) {
  return {
    id: "r1",
    research_task_id: "t1",
    title: "报告一",
    current_version_id: null,
    report_status: "draft",
    revision: 1,
    version_number: 1,
    content: null,
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function renderStage(path: string, element: ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={[path]}>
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

describe("素材阶段", () => {
  it("列出项目素材并展示离线存储根提示", async () => {
    mocks.assetList.mockResolvedValue({ items: [makeAsset()], total: 1, page: 1, page_size: 20 });
    mocks.storageRootList.mockResolvedValue({
      items: [{ id: "r1", storage_name: "外置盘", status: "offline" }],
      total: 1,
      page: 1,
      page_size: 100,
    });

    renderStage("/projects/p1/assets", <AssetsStagePage />);

    await waitFor(() => expect(screen.getByText("甲.png")).toBeTruthy());
    expect(screen.getByText(/外置盘 当前不可用/)).toBeTruthy();
  });

  it("缺失素材展示离线状态徽章而非伪造条目", async () => {
    mocks.assetList.mockResolvedValue({
      items: [makeAsset({ id: "a2", original_file_name: "断链.pdf", storage_status: "path_invalid" })],
      total: 1,
      page: 1,
      page_size: 20,
    });
    mocks.storageRootList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 100 });

    renderStage("/projects/p1/assets", <AssetsStagePage />);

    await waitFor(() => expect(screen.getByText("断链.pdf")).toBeTruthy());
    expect(screen.getByText("缺失")).toBeTruthy();
  });

  it("项目无素材时展示空状态入口", async () => {
    mocks.assetList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 20 });
    mocks.storageRootList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 100 });

    renderStage("/projects/p1/assets", <AssetsStagePage />);

    await waitFor(() => expect(screen.getByText("暂无项目素材")).toBeTruthy());
  });

  it("列表加载失败时展示错误提示与重试", async () => {
    mocks.assetList.mockRejectedValue({ code: "DB_BUSY", message: "", trace_id: "t-1" });
    mocks.storageRootList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 100 });

    renderStage("/projects/p1/assets", <AssetsStagePage />);

    await waitFor(() => expect(screen.getByText("数据库繁忙，请稍后重试")).toBeTruthy());
  });
});

describe("研究阶段", () => {
  it("列出项目研究任务并展示资料与报告入口", async () => {
    mocks.researchTaskList.mockResolvedValue({ items: [makeTask()], total: 1, page: 1, page_size: 20 });
    mocks.researchSourceList.mockResolvedValue({ items: [makeSource()], total: 1, page: 1, page_size: 20 });
    mocks.researchReportList.mockResolvedValue({ items: [makeReport()], total: 1, page: 1, page_size: 20 });

    renderStage("/projects/p1/research", <ResearchStagePage />);

    await waitFor(() => {
      expect(screen.getByText("研究甲")).toBeTruthy();
      expect(screen.getByText("来源一")).toBeTruthy();
      expect(screen.getByText("报告一")).toBeTruthy();
    });
  });

  it("任务无资料 / 报告时展示占位文案", async () => {
    mocks.researchTaskList.mockResolvedValue({ items: [makeTask()], total: 1, page: 1, page_size: 20 });
    mocks.researchSourceList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 20 });
    mocks.researchReportList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 20 });

    renderStage("/projects/p1/research", <ResearchStagePage />);

    await waitFor(() => expect(screen.getByText("该任务暂未收录资料来源。")).toBeTruthy());
    expect(screen.getByText("该任务暂未生成报告。")).toBeTruthy();
  });

  it("无研究任务时展示空状态", async () => {
    mocks.researchTaskList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 20 });

    renderStage("/projects/p1/research", <ResearchStagePage />);

    await waitFor(() => expect(screen.getByText("暂无研究任务")).toBeTruthy());
  });

  it("任务加载失败时展示错误提示", async () => {
    mocks.researchTaskList.mockRejectedValue({ code: "NOT_FOUND", message: "任务不存在", trace_id: "t-2" });

    renderStage("/projects/p1/research", <ResearchStagePage />);

    await waitFor(() => expect(screen.getByText("任务不存在")).toBeTruthy());
  });
});

describe("选题阶段", () => {
  it("展示后端缺口占位与选题中心 / 新建入口", () => {
    renderStage("/projects/p1/topics", <TopicsStagePage />);

    expect(screen.getByText("项目选题关联命令待接入")).toBeTruthy();
    expect(screen.getByRole("link", { name: "选题中心" })).toBeTruthy();
    expect(screen.getByRole("link", { name: "新建选题" })).toBeTruthy();
  });
});
