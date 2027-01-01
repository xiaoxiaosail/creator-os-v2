import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { StatusBadge, STATUS_REGISTRY, getStatusDefinition } from "./StatusBadge";

describe("StatusBadge 状态注册表", () => {
  it("覆盖 docs/20 §3.1 列出的全部状态域", () => {
    expect(STATUS_REGISTRY["ai_running"]).toBeTruthy();
    expect(STATUS_REGISTRY["approval_pending"]).toBeTruthy();
    expect(STATUS_REGISTRY["release_failed"]).toBeTruthy();
    expect(STATUS_REGISTRY["storage_offline"]).toBeTruthy();
    expect(STATUS_REGISTRY["prediction_insufficient"]).toBeTruthy();
  });

  it("未注册状态回退中性色并保留原始文案", () => {
    const definition = getStatusDefinition("unknown_status");
    expect(definition.tone).toBe("neutral");
    expect(definition.label).toBe("unknown_status");
  });

  it("渲染状态文案与图标（不只靠颜色）", () => {
    render(<StatusBadge status="ai_running" />);
    expect(screen.getByText("执行中")).toBeTruthy();
  });

  it("支持覆盖文案", () => {
    render(<StatusBadge status="ai_running" label="生成中" />);
    expect(screen.getByText("生成中")).toBeTruthy();
  });
});
