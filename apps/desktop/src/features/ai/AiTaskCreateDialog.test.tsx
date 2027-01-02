/**
 * AI 任务创建对话框测试（W5-12、docs/05 §8.2、§8.3、docs/12 §4）：
 * 名称必填、任务类型 / 通道选择、上下文勾选随提交 payload 发送、创建后提交并回显状态、
 * 创建失败错误提示。命令均为 mock，不访问 SQLite / 文件系统 / 真实 IPC。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../shared/ui";
import { AiTaskCreateDialog } from "./AiTaskCreateDialog";

const mocks = vi.hoisted(() => ({
  aiTaskCreate: vi.fn(),
  aiTaskSubmit: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeTask(overrides: Record<string, unknown> = {}) {
  return {
    id: "t1",
    task_name: "分析选题甲",
    task_type: "deep_research",
    connection_type: "external_mcp",
    provider_id: null,
    model_id: null,
    client_id: null,
    source_module: "workbench",
    source_object_type: null,
    source_object_id: null,
    related_project_id: null,
    task_status: "pending_submit",
    priority: 1,
    input_summary: null,
    input_reference: null,
    created_by: null,
    started_at: null,
    completed_at: null,
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function renderDialog(resources: Parameters<typeof AiTaskCreateDialog>[0]["resources"] = []) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter>
          <AiTaskCreateDialog open onClose={vi.fn()} resources={resources} />
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.aiTaskCreate.mockResolvedValue(makeTask());
  mocks.aiTaskSubmit.mockResolvedValue(makeTask({ task_status: "submitted" }));
});

describe("AI 任务创建对话框", () => {
  it("任务名称为空时提交按钮禁用，不调用创建命令", () => {
    renderDialog();
    const submit = screen.getByRole("button", { name: "提交任务" }) as HTMLButtonElement;
    expect(submit.disabled).toBe(true);
    expect(mocks.aiTaskCreate).not.toHaveBeenCalled();
  });

  it("填写名称后提交：先创建再提交，payload 携带类型 / 通道 / 上下文勾选", async () => {
    renderDialog([
      { uri: "topic://tp1", object_type: "topic", object_id: "tp1", title: "选题甲", included: true },
      { uri: "research://rs1", object_type: "research", object_id: "rs1", title: "资料乙", included: false },
    ]);

    fireEvent.change(screen.getByPlaceholderText("填写任务名称（例如：分析选题甲）"), {
      target: { value: "分析选题甲" },
    });

    fireEvent.click(screen.getByRole("button", { name: "提交任务" }));

    await waitFor(() => expect(mocks.aiTaskCreate).toHaveBeenCalledTimes(1));
    const payload = mocks.aiTaskCreate.mock.calls[0][0];
    expect(payload.task_name).toBe("分析选题甲");
    expect(payload.task_type).toBe("deep_research");
    expect(payload.connection_type).toBe("external_mcp");
    expect(payload.resources).toHaveLength(2);
    expect(payload.resources[0].included).toBe(true);
    expect(payload.resources[1].included).toBe(false);

    await waitFor(() => expect(mocks.aiTaskSubmit).toHaveBeenCalledWith("t1"));
    expect(await screen.findByText("任务已提交")).toBeTruthy();
  });

  it("取消勾选上下文后，提交 payload 中该资源 included 为 false", async () => {
    renderDialog([
      { uri: "topic://tp1", object_type: "topic", object_id: "tp1", title: "选题甲", included: true },
    ]);

    fireEvent.click(screen.getAllByRole("checkbox")[0]);
    fireEvent.change(screen.getByPlaceholderText("填写任务名称（例如：分析选题甲）"), {
      target: { value: "分析选题甲" },
    });
    fireEvent.click(screen.getByRole("button", { name: "提交任务" }));

    await waitFor(() => expect(mocks.aiTaskCreate).toHaveBeenCalledTimes(1));
    expect(mocks.aiTaskCreate.mock.calls[0][0].resources[0].included).toBe(false);
  });

  it("创建失败时展示错误提示，不进入已提交状态", async () => {
    mocks.aiTaskCreate.mockRejectedValue(new Error("连接外部 AI 客户端失败"));
    renderDialog();

    fireEvent.change(screen.getByPlaceholderText("填写任务名称（例如：分析选题甲）"), {
      target: { value: "分析选题甲" },
    });
    fireEvent.click(screen.getByRole("button", { name: "提交任务" }));

    await waitFor(() => expect(mocks.aiTaskSubmit).not.toHaveBeenCalled());
    expect(await screen.findByText("任务提交失败")).toBeTruthy();
  });
});
