import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { CommandPalette } from "./CommandPalette";

const groups = [
  {
    id: "nav",
    label: "导航",
    items: [
      { id: "p", label: "项目库" },
      { id: "a", label: "素材库" },
    ],
  },
];

describe("CommandPalette（docs/20 §2 CommandPalette、docs/05 §5.1）", () => {
  it("打开时渲染命令列表", () => {
    render(<CommandPalette open onClose={() => undefined} groups={groups} />);
    expect(screen.getByRole("dialog", { name: "命令面板" })).toBeTruthy();
    expect(screen.getByRole("option", { name: "项目库" })).toBeTruthy();
  });

  it("输入关键字过滤命令", () => {
    render(<CommandPalette open onClose={() => undefined} groups={groups} />);
    fireEvent.change(screen.getByLabelText("命令搜索"), { target: { value: "素材" } });
    expect(screen.queryByRole("option", { name: "项目库" })).toBeNull();
    expect(screen.getByRole("option", { name: "素材库" })).toBeTruthy();
  });

  it("Enter 触发当前命令并关闭", () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();
    render(
      <CommandPalette
        open
        onClose={onClose}
        groups={[{ id: "nav", label: "导航", items: [{ id: "p", label: "项目库", onSelect }] }]}
      />,
    );
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Enter" });
    expect(onSelect).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("Esc 关闭面板", () => {
    const onClose = vi.fn();
    render(<CommandPalette open onClose={onClose} groups={groups} />);
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
