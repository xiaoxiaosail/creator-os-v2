import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Select } from "./Select";

const options = [
  { value: "a", label: "选项 A" },
  { value: "b", label: "选项 B" },
];

describe("Select（docs/20 §2 Select）", () => {
  it("展开选项并选中后回调值", () => {
    const onChange = vi.fn();
    render(<Select options={options} value={null} onChange={onChange} />);
    fireEvent.click(screen.getByRole("button", { name: /请选择/ }));
    fireEvent.click(screen.getByRole("option", { name: "选项 A" }));
    expect(onChange).toHaveBeenCalledWith("a");
  });

  it("禁用选项不可选", () => {
    const onChange = vi.fn();
    render(<Select options={[{ ...options[0], disabled: true }]} value={null} onChange={onChange} />);
    fireEvent.click(screen.getByRole("button", { name: /请选择/ }));
    const option = screen.getByRole("option", { name: "选项 A" });
    expect(option.hasAttribute("disabled")).toBe(true);
  });
});
