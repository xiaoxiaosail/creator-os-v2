import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../shared/ui";
import { BackupsPage } from "./BackupsPage";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const NOW = "2027-01-01T08:00:00.000Z";

const backupRecord = {
  id: "bk-1",
  backup_type: "manual",
  backup_location: "local",
  backup_size: 4096,
  checksum: "cs-1",
  backup_status: "verified",
  created_at: NOW,
  completed_at: NOW,
  backup_scope: "database_and_assets",
  source_database_engine: "sqlite",
  database_schema_version: 3,
  app_version: "0.1.0",
  manifest_reference: null,
  encryption_status: "none",
  verified_at: NOW,
  retention_until: null,
  error_message: null,
};

function renderPage() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={["/settings/backups"]}>
        <ToastProvider>
          <BackupsPage />
        </ToastProvider>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("BackupsPage 备份与恢复（W4-08）", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockImplementation((cmd: string) => {
      switch (cmd) {
        case "backup_list":
          return Promise.resolve({ items: [backupRecord], total: 1, page: 1, page_size: 20 });
        case "restore_preview":
          return Promise.resolve({
            backup: backupRecord,
            objects: [
              { kind: "database", relative_name: "snapshot.db", size_bytes: 2048, checksum: null },
            ],
            risks: ["当前未提交的素材将被覆盖"],
            manifest_present: true,
          });
        case "restore_execute":
          return Promise.resolve({
            restore_record_id: "rr-1",
            backup_record_id: "bk-1",
            pre_restore_backup_id: "pre-1",
            status: "restored",
            verification_status: "ok",
            restored_schema_version: 3,
            restart_required: true,
          });
        default:
          return Promise.resolve({ items: [], total: 0, page: 1, page_size: 20 });
      }
    });
  });

  it("恢复预演→勾选知晓→二次确认后执行 restore_execute 并提示需要重启", async () => {
    renderPage();

    expect(await screen.findByText("数据库与素材")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "恢复" }));

    // 预演步骤：替换对象、风险提示、清单完整性
    expect(await screen.findByText("snapshot.db")).toBeTruthy();
    expect(screen.getByText("当前未提交的素材将被覆盖")).toBeTruthy();
    expect(screen.getByText("清单完整")).toBeTruthy();

    // 勾选知晓确认后进入确认步骤
    fireEvent.click(screen.getByRole("checkbox"));
    fireEvent.click(screen.getByRole("button", { name: "继续确认" }));

    expect(await screen.findByText("确认恢复为不可逆操作")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "确认恢复该备份" }));

    await waitFor(() => {
      const executeCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "restore_execute");
      expect(executeCalls.length).toBeGreaterThan(0);
      expect(executeCalls[0]?.[1]).toEqual({ backupId: "bk-1" });
    });
    expect(await screen.findByText("恢复完成，需要重启应用")).toBeTruthy();
  });
});
