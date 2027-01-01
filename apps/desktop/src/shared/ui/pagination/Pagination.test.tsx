import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Pagination } from "./Pagination";

describe("Pagination（docs/20 §2 Pagination）", () => {
  it("渲染总数与页码，下一页触发回调", () => {
    const onPageChange = vi.fn();
    render(<Pagination page={1} pageSize={10} total={57} onPageChange={onPageChange} />);
    expect(screen.getByText("共 57 条")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "下一页" }));
    expect(onPageChange).toHaveBeenCalledWith(2);
  });

  it("第一页上一页禁用", () => {
    render(<Pagination page={1} pageSize={10} total={57} onPageChange={() => undefined} />);
    expect(screen.getByRole("button", { name: "上一页" }).hasAttribute("disabled")).toBe(true);
  });
});
