/**
 * 项目工作台 · 分镜阶段页面测试（W5-08、docs/03 §4.8、docs/05 §7.8、docs/19 §3.2.4）：
 * 版本切换、镜头网格（排序 / 新增 / 删除）、右侧编辑面板、镜头素材缺失 / 在线占位、基于历史版本新建版本。
 * 命令均为 mock，不访问 SQLite、文件系统或真实 IPC。
 */

import type { ReactElement } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../../shared/ui";
import { StoryboardStagePage } from "./StoryboardStagePage";

const mocks = vi.hoisted(() => ({
  storyboardList: vi.fn(),
  storyboardGet: vi.fn(),
  storyboardShotCreate: vi.fn(),
  storyboardShotUpdate: vi.fn(),
  storyboardShotDelete: vi.fn(),
  storyboardShotReorder: vi.fn(),
  storyboardVersionCreate: vi.fn(),
  storyboardShotAssetAdd: vi.fn(),
  storyboardShotAssetRemove: vi.fn(),
  scriptList: vi.fn(),
  assetGet: vi.fn(),
}));

vi.mock("../../../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeAsset(overrides: Record<string, unknown> = {}) {
  return {
    id: "a1",
    file_name: "甲.png",
    original_file_name: "甲.png",
    media_type: "image",
    storage_status: "online",
    tags: [],
    ...overrides,
  };
}

function makeShot(overrides: Record<string, unknown> = {}) {
  return {
    id: "sh1",
    storyboard_version_id: "sb1",
    shot_number: 1,
    duration_ms: 3000,
    shot_size: "中景",
    camera_movement: "固定",
    visual_description: "开场画面",
    voiceover: "大家好",
    subtitle: null,
    audio_notes: null,
    location: null,
    production_notes: null,
    assets: [],
    ...overrides,
  };
}

function makeVersion(overrides: Record<string, unknown> = {}) {
  return {
    id: "sb1",
    project_id: "p1",
    script_version_id: "sv1",
    version_number: 1,
    revision: 1,
    total_duration_ms: 3000,
    storyboard_status: "draft",
    restored_from_version_id: null,
    created_by: null,
    created_at: NOW,
    shots: [makeShot()],
    ...overrides,
  };
}

function makeScript() {
  return {
    id: "sc1",
    project_id: "p1",
    title: "文案甲",
    current_version_id: "sv1",
    script_status: "draft",
    revision: 1,
    created_at: NOW,
    updated_at: NOW,
  };
}

function renderStage(element: ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={["/projects/p1/storyboard"]}>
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
  mocks.scriptList.mockResolvedValue({ items: [makeScript()], total: 1, page: 1, page_size: 1 });
});

describe("分镜阶段 · 空态与错误态", () => {
  it("无文案时创建分镜按钮禁用并提示先完成文案", async () => {
    mocks.scriptList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 1 });
    mocks.storyboardList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 50 });

    renderStage(<StoryboardStagePage />);

    await waitFor(() => expect(screen.getByText("本项目还没有分镜")).toBeTruthy());
    expect((screen.getByRole("button", { name: "创建分镜" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("有文案时空态展示创建入口", async () => {
    mocks.storyboardList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 50 });

    renderStage(<StoryboardStagePage />);

    await waitFor(() => expect(screen.getByText("本项目还没有分镜")).toBeTruthy());
    expect((screen.getByRole("button", { name: "创建分镜" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it("列表加载失败时展示错误码与重试", async () => {
    mocks.storyboardList.mockRejectedValue({ code: "DB_BUSY", message: "", trace_id: "t-1" });

    renderStage(<StoryboardStagePage />);

    await waitFor(() => expect(screen.getByText("错误码：DB_BUSY")).toBeTruthy());
  });
});

describe("分镜阶段 · 镜头网格与素材占位", () => {
  it("渲染版本、镜头卡片、总时长与在线素材", async () => {
    const version = makeVersion({
      shots: [
        makeShot({
          assets: [{ id: "sa1", shot_id: "sh1", asset_id: "a1", usage_type: "reference_image", created_at: NOW }],
        }),
      ],
    });
    mocks.storyboardList.mockResolvedValue({ items: [version], total: 1, page: 1, page_size: 50 });
    mocks.storyboardGet.mockResolvedValue(version);
    mocks.assetGet.mockResolvedValue(makeAsset());

    renderStage(<StoryboardStagePage />);

    await waitFor(() => {
      expect(screen.getByText("开场画面")).toBeTruthy();
      expect(screen.getByText("甲.png")).toBeTruthy();
      expect(screen.getByText("在线")).toBeTruthy();
    });
    expect(screen.getByText("v1 · 草稿")).toBeTruthy();
    expect(screen.getByText("镜头数：1")).toBeTruthy();
    expect(screen.getByText("总时长：3s")).toBeTruthy();
  });

  it("素材已删除时显示缺失占位，不抛错不留白", async () => {
    const version = makeVersion({
      shots: [
        makeShot({ assets: [{ id: "sa1", shot_id: "sh1", asset_id: "a9", usage_type: "reference_image", created_at: NOW }] }),
      ],
    });
    mocks.storyboardList.mockResolvedValue({ items: [version], total: 1, page: 1, page_size: 50 });
    mocks.storyboardGet.mockResolvedValue(version);
    mocks.assetGet.mockRejectedValue({ code: "NOT_FOUND", message: "素材不存在", trace_id: "t-2" });

    renderStage(<StoryboardStagePage />);

    await waitFor(() => expect(screen.getByText("缺失")).toBeTruthy());
  });
});

describe("分镜阶段 · 镜头变更", () => {
  it("新增镜头并按下一镜号提交", async () => {
    mocks.storyboardList.mockResolvedValue({ items: [makeVersion()], total: 1, page: 1, page_size: 50 });
    mocks.storyboardGet.mockResolvedValue(makeVersion());
    mocks.assetGet.mockResolvedValue(makeAsset());
    mocks.storyboardShotCreate.mockResolvedValue(
      makeShot({ id: "sh9", shot_number: 2, visual_description: "第二个镜头" }),
    );

    renderStage(<StoryboardStagePage />);
    await waitFor(() => expect(screen.getByText("开场画面")).toBeTruthy());

    fireEvent.click(screen.getByRole("button", { name: "新增镜头" }));

    await waitFor(() => expect(mocks.storyboardShotCreate).toHaveBeenCalled());
    expect(mocks.storyboardShotCreate.mock.calls[0][0].shot_number).toBe(2);
    expect(mocks.storyboardShotCreate.mock.calls[0][0].storyboard_version_id).toBe("sb1");
  });

  it("在右侧面板保存镜头修改", async () => {
    mocks.storyboardList.mockResolvedValue({ items: [makeVersion()], total: 1, page: 1, page_size: 50 });
    mocks.storyboardGet.mockResolvedValue(makeVersion());
    mocks.assetGet.mockResolvedValue(makeAsset());
    mocks.storyboardShotUpdate.mockResolvedValue(makeShot());

    renderStage(<StoryboardStagePage />);
    await waitFor(() => expect(screen.getByText("开场画面")).toBeTruthy());

    fireEvent.click(screen.getByText("开场画面"));
    fireEvent.change(screen.getByLabelText("画面描述"), { target: { value: "更新后的画面" } });
    fireEvent.click(screen.getByRole("button", { name: "保存修改" }));

    await waitFor(() => expect(mocks.storyboardShotUpdate).toHaveBeenCalled());
    expect(mocks.storyboardShotUpdate.mock.calls[0][0].id).toBe("sh1");
    expect(mocks.storyboardShotUpdate.mock.calls[0][0].visual_description).toBe("更新后的画面");
  });

  it("删除镜头后调用删除命令", async () => {
    mocks.storyboardList.mockResolvedValue({ items: [makeVersion()], total: 1, page: 1, page_size: 50 });
    mocks.storyboardGet.mockResolvedValue(makeVersion());
    mocks.assetGet.mockResolvedValue(makeAsset());
    mocks.storyboardShotDelete.mockResolvedValue(null);

    renderStage(<StoryboardStagePage />);
    await waitFor(() => expect(screen.getByText("开场画面")).toBeTruthy());

    fireEvent.click(screen.getByText("开场画面"));
    fireEvent.click(screen.getByRole("button", { name: /删除镜头/ }));

    await waitFor(() =>
      expect(mocks.storyboardShotDelete).toHaveBeenCalledWith({ id: "sh1", expected_revision: 1 }),
    );
  });

  it("下移镜头后按新顺序提交重排", async () => {
    const version = makeVersion({
      shots: [
        makeShot({ id: "sh1", shot_number: 1 }),
        makeShot({ id: "sh2", shot_number: 2, visual_description: "第二个镜头" }),
      ],
    });
    mocks.storyboardList.mockResolvedValue({ items: [version], total: 1, page: 1, page_size: 50 });
    mocks.storyboardGet.mockResolvedValue(version);
    mocks.assetGet.mockResolvedValue(makeAsset());
    mocks.storyboardShotReorder.mockResolvedValue(null);

    renderStage(<StoryboardStagePage />);
    await waitFor(() => expect(screen.getByText("第二个镜头")).toBeTruthy());

    fireEvent.click(screen.getByRole("button", { name: "下移镜头 1" }));

    await waitFor(() => expect(mocks.storyboardShotReorder).toHaveBeenCalled());
    expect(mocks.storyboardShotReorder.mock.calls[0][0].shot_ids).toEqual(["sh2", "sh1"]);
  });

  it("基于当前版本新建版本并携带来源版本", async () => {
    mocks.storyboardList.mockResolvedValue({ items: [makeVersion()], total: 1, page: 1, page_size: 50 });
    mocks.storyboardGet.mockResolvedValue(makeVersion());
    mocks.assetGet.mockResolvedValue(makeAsset());
    mocks.storyboardVersionCreate.mockResolvedValue(makeVersion({ id: "sb2", version_number: 2 }));

    renderStage(<StoryboardStagePage />);
    await waitFor(() => expect(screen.getByText("开场画面")).toBeTruthy());

    fireEvent.click(screen.getByRole("button", { name: "基于当前版本新建版本" }));

    await waitFor(() => expect(mocks.storyboardVersionCreate).toHaveBeenCalled());
    expect(mocks.storyboardVersionCreate.mock.calls[0][0].source_version_id).toBe("sb1");
  });
});
