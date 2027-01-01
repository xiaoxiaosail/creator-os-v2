import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Button } from "./Button";

describe("Button", () => {
  it("渲染主要按钮文案", () => {
    render(<Button>主要操作</Button>);
    expect(screen.getByRole("button", { name: "主要操作" })).toBeTruthy();
  });

  it("loading 态禁用并标记 busy", () => {
    render(<Button loading>提交</Button>);
    const button = screen.getByRole("button", { name: "提交" });
    expect(button.hasAttribute("disabled")).toBe(true);
    expect(button.getAttribute("aria-busy")).toBe("true");
  });

  it("disabled 态不可点击", () => {
    render(<Button disabled>禁用</Button>);
    expect(screen.getByRole("button", { name: "禁用" }).hasAttribute("disabled")).toBe(true);
  });
});
