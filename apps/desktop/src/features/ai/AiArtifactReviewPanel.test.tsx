/**
 * AI 产出物审核面板测试（W5-12、docs/05 §8.6、§8.8、docs/12 §2.2/§5）：
 * 拒绝原因必填；接受 / 部分接受 / 拒绝命令动作码正确；接受后可写回生成新版本；
 * 产物正文 / 差异缺失展示 —，不伪造；终态任务不展示受理操作。命令均为 mock。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../shared/ui";
import { AiArtifactReviewPanel } from "./AiArtifactReviewPanel";
import type { AiTaskDto } from "./ai-data";

const mocks = vi.hoisted(() => ({
  aiTaskApprovalDecide: vi.fn(),
  aiTaskReviewWriteback: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

const NOW = "2027-01-02T08:00:00Z";

function makeTask(overrides: Record<string, unknown> = {}): AiTaskDto {
  return {
    id: "t1",
    task_name: "文案优化",
    task_type: "copywriting",
    connection_type: "direct_api",
    provider_id: "provider-a",
    model_id: "model-a",
    client_id: null,
    source_module: "script",
    source_object_type: "script",
    source_object_id: "sc1",
    related_project_id: "p1",
    task_status: "pending_review",
    priority: 1,
    input_summary: "保持口播节奏，补充结尾引导",
    input_reference: null,
    created_by: null,
    started_at: NOW,
    completed_at: null,
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  } as AiTaskDto;
}

function makeDecision(overrides: Record<string, unknown> = {}) {
  return {
    task: makeTask(),
    approval_id: "ap1",
    approval_status: "accepted",
    review_comment: null,
    artifact_id: "ar1",
    artifact_review_status: "accepted",
    ...overrides,
  };
}

function renderPanel(task: AiTaskDto) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter>
          <AiArtifactReviewPanel task={task} />
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.aiTaskApprovalDecide.mockResolvedValue(makeDecision());
  mocks.aiTaskReviewWriteback.mockResolvedValue({
    target_object_type: "script",
    target_object_id: "sc1",
    new_version_id: "sv2",
    new_version_number: 2,
  });
});

describe("AI 产出物审核面板", () => {
  it("缺失产物正文与差异时展示 —，不伪造产出内容", () => {
    renderPanel(makeTask());
    expect(screen.getAllByText("—").length).toBeGreaterThan(0);
    expect(screen.getByText("格式化产出")).toBeTruthy();
    expect(screen.getByText("原文对比（当前版本 / AI 建议）")).toBeTruthy();
  });

  it("拒绝时未填原因阻断提交，不调用审核命令", async () => {
    renderPanel(makeTask());
    fireEvent.click(screen.getByRole("button", { name: "拒绝" }));
    fireEvent.click(screen.getByRole("button", { name: "提交审核结论" }));
    expect(await screen.findByText("拒绝时必须填写原因")).toBeTruthy();
    expect(mocks.aiTaskApprovalDecide).not.toHaveBeenCalled();
  });

  it("填写拒绝原因后提交，动作码为 rejected 并携带意见", async () => {
    renderPanel(makeTask());
    fireEvent.click(screen.getByRole("button", { name: "拒绝" }));
    fireEvent.change(screen.getByPlaceholderText("不符合事实 / 风格不符 / 过于冗长 / 结构不合适 / 其他，可补充说明。"), {
      target: { value: "风格不符" },
    });
    fireEvent.click(screen.getByRole("button", { name: "提交审核结论" }));

    await waitFor(() => expect(mocks.aiTaskApprovalDecide).toHaveBeenCalledTimes(1));
    const payload = mocks.aiTaskApprovalDecide.mock.calls[0][0];
    expect(payload.task_id).toBe("t1");
    expect(payload.action).toBe("rejected");
    expect(payload.comment).toBe("风格不符");
    expect(payload.accepted_items).toEqual([]);
  });

  it("接受后展示写回入口；写回成功生成新版本，不覆盖原稿", async () => {
    renderPanel(makeTask());
    fireEvent.click(screen.getByRole("button", { name: "接受" }));
    fireEvent.click(screen.getByRole("button", { name: "提交审核结论" }));

    await waitFor(() => expect(mocks.aiTaskApprovalDecide).toHaveBeenCalledTimes(1));
    const writebackButton = await screen.findByRole("button", { name: "写回生成新版本" });
    fireEvent.click(writebackButton);

    await waitFor(() => expect(mocks.aiTaskReviewWriteback).toHaveBeenCalledWith("t1"));
    expect(await screen.findByText("新版本已生成")).toBeTruthy();
    expect(screen.getByText(/版本 v2/)).toBeTruthy();
  });

  it("部分接受动作码为 partial_accepted；终态任务不展示受理操作", async () => {
    renderPanel(makeTask());
    fireEvent.click(screen.getByRole("button", { name: "部分接受" }));
    fireEvent.click(screen.getByRole("button", { name: "提交审核结论" }));
    await waitFor(() => expect(mocks.aiTaskApprovalDecide).toHaveBeenCalledTimes(1));
    expect(mocks.aiTaskApprovalDecide.mock.calls[0][0].action).toBe("partial_accepted");

    vi.clearAllMocks();
    renderPanel(makeTask({ task_status: "accepted" }));
    expect(screen.queryByRole("button", { name: "提交审核结论" })).toBeNull();
    expect(screen.getByText("任务当前状态不可受理审核；终态结论与写回结果以任务记录为准。")).toBeTruthy();
  });
});
