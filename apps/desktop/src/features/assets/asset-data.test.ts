/**
 * 素材中心数据层纯函数测试（W5-03）：状态映射回退、大小 / 时长 / 尺寸格式化、
 * 标题回退、字典映射与导入任务可操作判定。
 */

import { describe, expect, it } from "vitest";
import {
  assetTitle,
  availabilityDefinition,
  dimensionLabel,
  fallbackText,
  formatDurationMs,
  formatFileSize,
  importStatusDefinition,
  isCancellableImport,
  isRetryableImport,
  mediaTypeDefinition,
  storageRootNameMap,
  storageStatusDefinition,
  tagNameMap,
} from "./asset-data";

describe("素材状态映射（W5-03）", () => {
  it("已登记媒体类型 / 存储状态 / 导入状态 / 位置可用性返回中文标签与配色", () => {
    expect(mediaTypeDefinition("video").label).toBe("视频");
    expect(storageStatusDefinition("path_invalid").label).toBe("缺失");
    expect(importStatusDefinition("failed").label).toBe("失败");
    expect(availabilityDefinition("unavailable").label).toBe("不可用");
  });

  it("未登记状态回退中性并保留原文案，空值展示 —", () => {
    expect(mediaTypeDefinition("unknown-x").label).toBe("unknown-x");
    expect(mediaTypeDefinition("unknown-x").variant).toBe("neutral");
    expect(storageStatusDefinition(null).label).toBe("—");
    expect(importStatusDefinition(undefined).label).toBe("—");
  });
});

describe("素材展示格式化（W5-03）", () => {
  it("文件大小：空值 —，按 B/KB/MB/GB 换算", () => {
    expect(formatFileSize(null)).toBe("—");
    expect(formatFileSize(512)).toBe("512 B");
    expect(formatFileSize(1024)).toBe("1.0 KB");
    expect(formatFileSize(1024 * 1024 * 3)).toBe("3.0 MB");
    expect(formatFileSize(1024 * 1024 * 1024 * 2)).toBe("2.0 GB");
  });

  it("时长：空值 —，毫秒换算秒 / 分秒", () => {
    expect(formatDurationMs(null)).toBe("—");
    expect(formatDurationMs(3000)).toBe("3s");
    expect(formatDurationMs(90_000)).toBe("1m 30s");
  });

  it("尺寸：宽高任一缺失展示 —", () => {
    expect(dimensionLabel({ width: 1920, height: 1080 })).toBe("1920 × 1080");
    expect(dimensionLabel({ width: null, height: 1080 })).toBe("—");
  });

  it("素材标题优先原始文件名，回退存储文件名，均空展示 —", () => {
    expect(assetTitle({ original_file_name: "原片.mp4", file_name: "hash.mp4" })).toBe("原片.mp4");
    expect(assetTitle({ original_file_name: "", file_name: "hash.mp4" })).toBe("hash.mp4");
    expect(assetTitle({ original_file_name: null, file_name: null })).toBe("—");
  });

  it("空文本回退：空白串展示 —", () => {
    expect(fallbackText("   ")).toBe("—");
    expect(fallbackText("标题")).toBe("标题");
  });
});

describe("字典映射与导入任务判定（W5-03）", () => {
  it("标签 / 存储根 id → 名称映射", () => {
    const tags = tagNameMap([
      { id: "t1", tag_name: "工地" },
      { id: "t2", tag_name: "外墙" },
    ]);
    expect(tags.get("t1")).toBe("工地");
    expect(tags.has("t9")).toBe(false);

    const roots = storageRootNameMap([{ id: "r1", storage_name: "本机素材盘" }]);
    expect(roots.get("r1")).toBe("本机素材盘");
  });

  it("导入任务：失败可重试，等待 / 复制 / 校验可取消，终态不可操作", () => {
    expect(isRetryableImport("failed")).toBe(true);
    expect(isRetryableImport("completed")).toBe(false);
    expect(isCancellableImport("pending")).toBe(true);
    expect(isCancellableImport("copying")).toBe(true);
    expect(isCancellableImport("verifying")).toBe(true);
    expect(isCancellableImport("completed")).toBe(false);
    expect(isCancellableImport("cancelled")).toBe(false);
  });
});
