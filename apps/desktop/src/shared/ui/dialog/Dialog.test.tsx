import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Dialog } from "./Dialog";

describe("Dialog 焦点与关闭（docs/20 §6、docs/05 §11.5）", () => {
  it("打开时渲染标题与主体", () => {
    render(<Dialog open onClose={() => undefined} title="确认操作" description="说明">
      <p>对话框内容</p>
    </Dialog>);
    expect(screen.getByRole("dialog", { name: "确认操作" })).toBeTruthy();
    expect(screen.getByText("对话框内容")).toBeTruthy();
  });

  it("Esc 触发 onClose", () => {
    const onClose = vi.fn();
    render(<Dialog open onClose={onClose} title="确认操作"><p>内容</p></Dialog>);
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("点击遮罩关闭（closeOnOverlay 默认 true）", () => {
    const onClose = vi.fn();
    render(<Dialog open onClose={onClose} title="确认操作"><p>内容</p></Dialog>);
    const overlay = screen.getByRole("dialog").parentElement?.firstElementChild as HTMLElement;
    fireEvent.click(overlay);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("关闭后不渲染对话框", () => {
    render(<Dialog open={false} onClose={() => undefined} title="确认操作"><p>内容</p></Dialog>);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
