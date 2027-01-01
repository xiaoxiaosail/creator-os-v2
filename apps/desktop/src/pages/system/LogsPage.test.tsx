import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { LogsPage } from "./LogsPage";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";

const logEntry = {
  id: "log-1",
  log_level: "info",
  module_name: "backup",
  event_code: "backup.created",
  message: "备份任务已创建",
  context: null,
  created_at: NOW,
};

function renderPage() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={["/settings/logs"]}>
        <LogsPage />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("LogsPage 系统日志（W4-08）", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "system_log_list") {
        return Promise.resolve({ items: [logEntry], total: 1, page: 1, page_size: 20 });
      }
      return Promise.resolve({ items: [], total: 0, page: 1, page_size: 20 });
    });
  });

  it("展示日志级别、模块、事件码与消息", async () => {
    renderPage();

    expect(await screen.findByText("backup.created")).toBeTruthy();
    expect(screen.getByText("备份任务已创建")).toBeTruthy();
    expect(screen.getByText("backup")).toBeTruthy();
    expect(screen.getByText("info")).toBeTruthy();
  });
});
