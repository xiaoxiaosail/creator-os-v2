/**
 * AssetPicker 选择器测试（W5-03、docs/20 §3.2）：空态引导、多选回传 id、初始已选回显、类型筛选透传。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AssetDto, TagDto } from "../../ipc/bindings";
import { AssetPicker } from "./AssetPicker";

const mocks = vi.hoisted(() => ({
  assetList: vi.fn(),
  tagList: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

function page<T>(items: T[]) {
  return { items, total: items.length, page: 1, page_size: 20 };
}

function makeAsset(overrides: Partial<AssetDto> = {}): AssetDto {
  return {
    id: "a1",
    file_name: "hash-a1.mp4",
    original_file_name: "素材甲.mp4",
    file_extension: "mp4",
    mime_type: "video/mp4",
    file_size: 1024 * 1024 * 8,
    sha256: "sha-a1",
    media_type: "video",
    duration_ms: 10_000,
    width: null,
    height: null,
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

function renderPicker(props: Partial<Parameters<typeof AssetPicker>[0]> = {}) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  const onConfirm = vi.fn();
  const onClose = vi.fn();
  render(
    <QueryClientProvider client={queryClient}>
      <AssetPicker open onClose={onClose} onConfirm={onConfirm} {...props} />
    </QueryClientProvider>,
  );
  return { onConfirm, onClose };
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.assetList.mockResolvedValue(page([]));
  mocks.tagList.mockResolvedValue([makeTag()]);
});

describe("AssetPicker（W5-03）", () => {
  it("素材库为空时展示引导导入空态，确认按钮禁用", async () => {
    renderPicker();
    expect(await screen.findByText("素材库为空")).toBeTruthy();
    const emptyConfirm = screen.getByRole("button", { name: /确认选择（0）/ }) as HTMLButtonElement;
    expect(emptyConfirm.disabled).toBe(true);
  });

  it("多选两项后确认回传对应 asset id", async () => {
    mocks.assetList.mockResolvedValue(
      page([makeAsset(), makeAsset({ id: "a2", original_file_name: "素材乙.jpg", media_type: "image", file_size: 2048 })]),
    );
    const { onConfirm, onClose } = renderPicker();

    expect(await screen.findByText("素材甲.mp4")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("选择 素材甲.mp4"));
    fireEvent.click(screen.getByLabelText("选择 素材乙.jpg"));

    const confirmButton = screen.getByRole("button", { name: "确认选择（2）" }) as HTMLButtonElement;
    expect(confirmButton.disabled).toBe(false);
    fireEvent.click(confirmButton);

    await waitFor(() => expect(onConfirm).toHaveBeenCalledWith(["a1", "a2"]));
    expect(onClose).toHaveBeenCalled();
  });

  it("初始已选回显，打开时不残留上次选择", async () => {
    mocks.assetList.mockResolvedValue(page([makeAsset(), makeAsset({ id: "a2", original_file_name: "素材乙.jpg", media_type: "image" })]));
    renderPicker({ initialSelected: ["a2"] });

    expect(await screen.findByText("素材甲.mp4")).toBeTruthy();
    const checked = screen.getByLabelText("选择 素材乙.jpg") as HTMLInputElement;
    expect(checked.checked).toBe(true);
    const unchecked = screen.getByLabelText("选择 素材甲.mp4") as HTMLInputElement;
    expect(unchecked.checked).toBe(false);
  });

  it("类型筛选把 media_type 透传给素材列表命令", async () => {
    renderPicker();
    await screen.findByText("素材库为空");

    fireEvent.click(screen.getByLabelText("按媒体类型筛选"));
    fireEvent.click(screen.getByRole("option", { name: "图片" }));

    await waitFor(() => {
      const lastCall = mocks.assetList.mock.calls.at(-1)?.[0];
      expect(lastCall.media_type).toBe("image");
    });
  });
});
