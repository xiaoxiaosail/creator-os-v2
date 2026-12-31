import { describe, expect, it } from "vitest";
import { computeLineDiff, collapseUnchanged } from "./DiffViewer";

describe("computeLineDiff（docs/20 §3.1 DiffViewer）", () => {
  it("识别新增、删除与未变行", () => {
    const lines = computeLineDiff("第一段\n第二段\n第三段", "第一段\n第二段改\n第三段\n第四段");
    const types = lines.map((line) => line.type);
    expect(types).toContain("unchanged");
    expect(types).toContain("removed");
    expect(types).toContain("added");
  });

  it("折叠超长相同片段", () => {
    const unchanged = Array.from({ length: 10 }, (_, i) => `行 ${i}`).join("\n");
    const collapsed = collapseUnchanged(computeLineDiff(unchanged, unchanged), 5, 2);
    expect(collapsed.some((line) => line.text.startsWith("__collapsed_"))).toBe(true);
  });
});
