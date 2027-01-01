import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Progress } from "./Progress";

describe("Progress（docs/20 §2 Progress）", () => {
  it("确定态展示百分比与 aria-valuenow", () => {
    render(<Progress value={68} />);
    const bar = screen.getByRole("progressbar");
    expect(bar.getAttribute("aria-valuenow")).toBe("68");
  });

  it("不确定态不伪造百分比", () => {
    render(<Progress value={null} />);
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBeNull();
  });
});
