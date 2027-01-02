/**
 * 底部状态栏测试（W4-12、docs/03 §2.1、docs/17 §5.1/§5.5）：
 * 真实 IPC 三态（成功 / 空 / 失败）断言；不出现 M0 静态「未接入」文案，缺失字段显示 `—`。
 * 命令与存储均为 mock；不访问 SQLite、文件系统或真实 IPC。
 */

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { StatusBar } from "./StatusBar";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-02T08:00:00.000Z";

/** 读取元素递归文本内容（仓库未注册 jest-dom 断言，直接比对 textContent）。 */
const textOf = (element: HTMLElement) => element.textContent ?? "";

function healthItems(overrides: Array<Partial<{ name: string; status: string; detail: string | null }>> = []) {
  const base = [
    { name: "db", status: "healthy", detail: "可达", latency_ms: 12 },
    { name: "nas", status: "disabled", detail: "未配置存储根", latency_ms: null },
    { name: "background_jobs", status: "disabled", detail: "后台调度未启用", latency_ms: null },
    { name: "mcp", status: "disabled", detail: "MCP 适配器未接入本视图", latency_ms: null },
    { name: "ai_provider", status: "disabled", detail: "服务商未配置", latency_ms: null },
  ];
  return base.map((item, index) => ({ ...item, ...(overrides[index] ?? {}) }));
}

function renderBar() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <StatusBar />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  invokeMock.mockReset();
});

describe("底部状态栏（W4-12）", () => {
  it("成功态：数据库 / NAS / 后台任务取健康快照真实状态，迁移 head 取数据库状态，同步缺失显示 —", async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "app_health_get") {
        return Promise.resolve({ checked_at: NOW, items: healthItems() });
      }
      if (cmd === "database_status_get") {
        return Promise.resolve({
          engine: "sqlite",
          reachable: true,
          schema_version: 3,
          migration_count: 3,
          failed_migrations: 0,
        });
      }
      return Promise.resolve({ items: [], total: 0, page: 1, page_size: 20 });
    });

    renderBar();

    await waitFor(() => {
      expect(textOf(screen.getByTestId("status-db"))).toContain("数据库：健康（迁移 v3）");
      expect(textOf(screen.getByTestId("status-nas"))).toContain("NAS：未启用");
      expect(textOf(screen.getByTestId("status-jobs"))).toContain("后台任务：未启用");
      expect(textOf(screen.getByTestId("status-sync"))).toContain("同步：—");
    });
    expect(screen.queryByText(/未接入/)).toBeNull();
  });

  it("空态：健康快照无对应项、数据库状态缺失时各段显示 —，不伪造在线状态", async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "app_health_get") return Promise.resolve({ checked_at: NOW, items: [] });
      if (cmd === "database_status_get") return Promise.resolve(null);
      return Promise.resolve({ items: [], total: 0, page: 1, page_size: 20 });
    });

    renderBar();

    await waitFor(() => {
      expect(textOf(screen.getByTestId("status-db"))).toContain("数据库：—（迁移 —）");
      expect(textOf(screen.getByTestId("status-nas"))).toContain("NAS：—");
      expect(textOf(screen.getByTestId("status-jobs"))).toContain("后台任务：—");
      expect(textOf(screen.getByTestId("status-sync"))).toContain("同步：—");
    });
    expect(screen.queryByText(/未接入|健康|已连接/)).toBeNull();
  });

  it("失败态：命令拒绝时显示获取失败错误态，不崩溃、不吞错", async () => {
    invokeMock.mockRejectedValue({
      code: "INTERNAL_ERROR",
      message: "内部错误，请稍后重试",
      trace_id: "t-1",
    });

    renderBar();

    await waitFor(() => {
      expect(textOf(screen.getByTestId("status-db"))).toContain("获取失败");
      expect(textOf(screen.getByTestId("status-nas"))).toContain("获取失败");
      expect(textOf(screen.getByTestId("status-jobs"))).toContain("获取失败");
      expect(textOf(screen.getByTestId("status-sync"))).toContain("同步：—");
    });
    expect(screen.queryByText(/未接入/)).toBeNull();
  });
});
