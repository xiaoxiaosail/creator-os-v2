import { describe, expect, it } from "vitest";
import type { PlatformDto } from "../../ipc/bindings";
import {
  isValidProjectId,
  nextStageSlug,
  resolvePlatformName,
  stageNavState,
} from "./workspace-data";

const PLATFORMS = [
  { id: "pl-1", platform_name: "抖音" },
  { id: "pl-2", platform_name: "小红书" },
] as unknown as PlatformDto[];

describe("workspace-data 项目工作台框架映射（W4-06）", () => {
  it("阶段导航状态：已完成 / 进行中 / 未开始", () => {
    expect(stageNavState("script", "overview")).toBe("done");
    expect(stageNavState("script", "script")).toBe("current");
    expect(stageNavState("script", "storyboard")).toBe("upcoming");
  });

  it("当前阶段未知时，所有阶段都按未开始展示，不伪造进度", () => {
    expect(stageNavState("unknown", "overview")).toBe("upcoming");
    expect(stageNavState(undefined, "script")).toBe("upcoming");
  });

  it("下一阶段：中间阶段返回后续 slug，末阶段与未知阶段返回 null", () => {
    expect(nextStageSlug("script")).toBe("storyboard");
    expect(nextStageSlug("history")).toBeNull();
    expect(nextStageSlug("unknown")).toBeNull();
  });

  it("UUID 校验：合法 UUID 通过，空值 / 非法格式拦截", () => {
    expect(isValidProjectId("123e4567-e89b-42d3-a567-426614174000")).toBe(true);
    expect(isValidProjectId("not-a-uuid")).toBe(false);
    expect(isValidProjectId(undefined)).toBe(false);
  });

  it("平台名称解析：命中返回名称，未命中回退空串，不渲染原始 id", () => {
    expect(resolvePlatformName([...PLATFORMS], "pl-1")).toBe("抖音");
    expect(resolvePlatformName([...PLATFORMS], "pl-missing")).toBe("");
  });
});
