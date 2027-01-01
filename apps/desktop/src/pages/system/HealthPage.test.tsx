import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HealthPage } from "./HealthPage";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";

const HEALTH_ITEMS = [
  { name: "db", status: "healthy", detail: "可达", latency_ms: 12 },
  { name: "nas", status: "disabled", detail: "未配置存储根", latency_ms: null },
  { name: "background_jobs", status: "disabled", detail: "后台调度未启用", latency_ms: null },
  { name: "mcp", status: "disabled", detail: "MCP 适配器未接入本视图", latency_ms: null },
  { name: "ai_provider", status: "disabled", detail: "服务商未配置", latency_ms: null },
];

function renderPage() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={["/settings/health"]}>
        <HealthPage />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("HealthPage 系统健康（W4-08）", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "app_health_get") {
        return Promise.resolve({ checked_at: NOW, items: HEALTH_ITEMS });
      }
      return Promise.resolve({ items: [], total: 0, page: 1, page_size: 20 });
    });
  });

  it("固定展示 5 项健康快照；disabled 项展示原因", async () => {
    renderPage();

    expect(await screen.findByText("数据库")).toBeTruthy();
    expect(screen.getByText("存储 / NAS")).toBeTruthy();
    expect(screen.getByText("后台任务")).toBeTruthy();
    expect(screen.getByText("MCP 服务")).toBeTruthy();
    expect(screen.getByText("AI 服务商")).toBeTruthy();

    expect(screen.getByText("未配置存储根")).toBeTruthy();
    expect(screen.getAllByText("未执行探测").length).toBeGreaterThan(0);
  });
});
