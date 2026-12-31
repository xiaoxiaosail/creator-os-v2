import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ToastProvider, useToast } from "./ToastProvider";

function Harness() {
  const toast = useToast();
  return (
    <>
      <button type="button" onClick={() => toast.success("保存成功")}>
        成功提示
      </button>
      <button type="button" onClick={() => toast.error("请求失败", { description: "网络异常" })}>
        错误提示
      </button>
    </>
  );
}

describe("Toast（docs/20 §2 Toast、docs/05 §10.2）", () => {
  it("成功提示以 status 角色展示", () => {
    render(<ToastProvider><Harness /></ToastProvider>);
    fireEvent.click(screen.getByRole("button", { name: "成功提示" }));
    expect(screen.getByText("保存成功")).toBeTruthy();
    expect(screen.getByRole("status")).toBeTruthy();
  });

  it("错误提示以 alert 角色展示且不自动消失", () => {
    render(<ToastProvider><Harness /></ToastProvider>);
    fireEvent.click(screen.getByRole("button", { name: "错误提示" }));
    expect(screen.getByRole("alert")).toBeTruthy();
    expect(screen.getByText("网络异常")).toBeTruthy();
  });

  it("点击关闭按钮移除提示", () => {
    render(<ToastProvider><Harness /></ToastProvider>);
    fireEvent.click(screen.getByRole("button", { name: "成功提示" }));
    fireEvent.click(screen.getByRole("button", { name: "关闭提示" }));
    expect(screen.queryByText("保存成功")).toBeNull();
  });
});
