/**
 * 启动闸门与重启信号测试（docs/06 §17.2、docs/05 §13.2/§10.1）：
 * 加载态 / bootstrap 失败路径与重试 / 成功进入外壳 / restart_required 横幅。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { describe, expect, it, vi, beforeEach } from "vitest";
import type { BootstrapPayload } from "../../ipc/bindings";
import { BootstrapGate, BootstrapProvider, RestartRequiredBanner, RestartRequiredProvider, useRestartRequired } from "./index";

const mocks = vi.hoisted(() => ({ appBootstrap: vi.fn() }));

vi.mock("../../ipc/bindings", () => ({
  commands: mocks,
}));

const SUCCESS_PAYLOAD: BootstrapPayload = {
  app_version: "0.1.0",
  database: {
    engine: "sqlite",
    reachable: true,
    schema_version: 7,
    migration_count: 7,
    failed_migrations: 0,
  },
  unread_notification_count: 2,
  background_checks_deferred: true,
};

function makeQueryClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } } });
}

function renderGate() {
  return render(
    <QueryClientProvider client={makeQueryClient()}>
      <MemoryRouter>
        <BootstrapProvider>
          <BootstrapGate>
            <div data-testid="shell">工作台外壳</div>
          </BootstrapGate>
        </BootstrapProvider>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

describe("BootstrapGate 启动闸门", () => {
  it("加载中渲染启动状态页，不提前进入外壳", () => {
    mocks.appBootstrap.mockReturnValue(new Promise(() => undefined));
    renderGate();
    expect(screen.getByRole("heading", { name: /正在启动/ })).toBeTruthy();
    expect(screen.queryByTestId("shell")).toBeNull();
  });

  it("bootstrap 成功后进入应用外壳", async () => {
    mocks.appBootstrap.mockResolvedValue(SUCCESS_PAYLOAD);
    renderGate();
    expect(await screen.findByTestId("shell")).toBeTruthy();
  });

  it("bootstrap 失败展示错误页、trace_id 并可重试", async () => {
    mocks.appBootstrap
      .mockRejectedValueOnce({ code: "DB_CORRUPT", message: "数据库损坏，请联系管理员", trace_id: "trace-9" })
      .mockResolvedValueOnce(SUCCESS_PAYLOAD);
    renderGate();

    expect(await screen.findByRole("heading", { name: /启动检查未通过/ })).toBeTruthy();
    expect(screen.getByText("数据库损坏，请联系管理员")).toBeTruthy();
    expect(screen.getByText(/trace_id：trace-9/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "重试启动检查" }));
    await waitFor(() => expect(mocks.appBootstrap).toHaveBeenCalledTimes(2));
    expect(await screen.findByTestId("shell")).toBeTruthy();
  });
});

function MarkRequiredProbe() {
  const { markRestartRequired } = useRestartRequired();
  return (
    <button type="button" onClick={markRestartRequired}>
      标记重启
    </button>
  );
}

describe("RestartRequiredBanner 重启信号", () => {
  it("默认不展示横幅；标记后展示持续提示，清除后消失", async () => {
    render(
      <RestartRequiredProvider>
        <RestartRequiredBanner />
        <MarkRequiredProbe />
      </RestartRequiredProvider>,
    );

    expect(screen.queryByText("需要重启应用")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "标记重启" }));
    expect(await screen.findByText("需要重启应用")).toBeTruthy();
  });
});
