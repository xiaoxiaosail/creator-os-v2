/**
 * 错误边界测试（docs/05 §10.5、§13.4）：捕获渲染异常、归一化安全信封、
 * 展示 trace_id、提供重试 / 返回工作台 / 复制诊断信息，不白屏。
 */

import { render, screen, fireEvent } from "@testing-library/react";
import { MemoryRouter, useLocation } from "react-router-dom";
import { useState, type ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import { AppErrorBoundary } from "./AppErrorBoundary";

function AlwaysBoom(): ReactNode {
  throw new Error("boom secret path /home/user/secrets.db");
}

function EnvelopeBoom(): ReactNode {
  throw { code: "DB_CORRUPT", message: "数据库损坏，请联系管理员", trace_id: "trace-7" };
}

/** 第 1 次（attempt=0）抛错，父级在边界重置后重试一次即恢复。 */
function Boom({ attempt }: { attempt: number }): ReactNode {
  if (attempt === 0) {
    throw new Error("boom secret path /home/user/secrets.db");
  }
  return <div data-testid="recovered">已恢复</div>;
}

function LocationProbe() {
  const location = useLocation();
  return <div data-testid="location">{location.pathname}</div>;
}

function renderBoundary(children: ReactNode) {
  return render(
    <MemoryRouter initialEntries={["/projects"]}>
      <LocationProbe />
      <AppErrorBoundary level="route">{children}</AppErrorBoundary>
    </MemoryRouter>,
  );
}

function renderRecoveryHarness() {
  function Harness(): ReactNode {
    const [attempt, setAttempt] = useState(0);
    return (
      <MemoryRouter initialEntries={["/projects"]}>
        <LocationProbe />
        <AppErrorBoundary level="route" onReset={() => setAttempt((a) => a + 1)}>
          <Boom attempt={attempt} />
        </AppErrorBoundary>
      </MemoryRouter>
    );
  }
  return render(<Harness />);
}

describe("AppErrorBoundary 全局错误边界", () => {
  it("捕获未处理渲染异常并展示兜底页，不白屏", () => {
    renderBoundary(<AlwaysBoom />);
    expect(screen.getByRole("heading", { name: "页面出现异常" })).toBeTruthy();
    expect(screen.getByText(/错误码：INTERNAL_ERROR/)).toBeTruthy();
  });

  it("非信封错误不透传原始消息 / 路径", () => {
    renderBoundary(<AlwaysBoom />);
    expect(screen.queryByText(/boom secret/)).toBeNull();
    expect(screen.queryByText(/secrets.db/)).toBeNull();
  });

  it("归一化信封保留错误码与 trace_id", () => {
    renderBoundary(<EnvelopeBoom />);
    expect(screen.getByText("数据库损坏，请联系管理员")).toBeTruthy();
    expect(screen.getByText(/trace_id：trace-7/)).toBeTruthy();
  });

  it("重新加载此页触发重置并在子节点恢复后重渲染", () => {
    renderRecoveryHarness();
    fireEvent.click(screen.getByRole("button", { name: /重新加载此页/ }));
    expect(screen.getByTestId("recovered")).toBeTruthy();
  });

  it("返回工作台跳转根路由", () => {
    renderBoundary(<AlwaysBoom />);
    fireEvent.click(screen.getByRole("button", { name: "返回工作台" }));
    expect(screen.getByTestId("location").textContent).toBe("/");
  });

  it("复制诊断信息写入归一化文本（剪贴板不可用时静默降级）", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    renderBoundary(<AlwaysBoom />);
    fireEvent.click(screen.getByRole("button", { name: "复制诊断信息" }));
    expect(writeText).toHaveBeenCalledTimes(1);
    expect(writeText.mock.calls[0][0]).toContain("INTERNAL_ERROR");
  });
});
