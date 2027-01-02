/**
 * AI 工作台框架测试（W4-09、docs/18 §4.2 `/ai`、docs/09 §3.3/§5.2、docs/19 §7.1）：
 * 五页签框架、任务 / 审批列表、审批卡今日 / 历史分组、审批抽屉受理与必填意见校验、操作记录时间轴。
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../shared/ui";
import type { ApprovalDto, AuditLogEntry, AiTaskDto } from "../../ipc/bindings";
import { AiWorkbenchPage } from "./AiWorkbenchPage";

const mocks = vi.hoisted(() => ({
  aiTaskList: vi.fn(),
  aiTaskGet: vi.fn(),
  aiApprovalList: vi.fn(),
  aiApprovalGet: vi.fn(),
  aiApprovalDecide: vi.fn(),
  aiApprovalCancel: vi.fn(),
  auditLogList: vi.fn(),
  appHealthGet: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

function page<T>(items: T[]) {
  return { items, total: items.length, page: 1, page_size: 20 };
}

function makeTask(overrides: Partial<AiTaskDto> = {}): AiTaskDto {
  return {
    id: "task-1",
    task_name: "生成开场文案",
    task_type: "draft_generate",
    connection_type: "direct_api",
    provider_id: "provider-a",
    model_id: "model-x",
    client_id: null,
    source_module: "script",
    source_object_type: "script",
    source_object_id: "sc-1",
    related_project_id: "p-1",
    task_status: "running",
    priority: 1,
    input_summary: "为短视频生成 3 条开场文案",
    input_reference: null,
    created_by: "u-1",
    started_at: "2027-01-01T08:10:00Z",
    completed_at: null,
    created_at: "2027-01-01T08:00:00Z",
    updated_at: "2027-01-01T08:10:00Z",
    ...overrides,
  };
}

function makeApproval(overrides: Partial<ApprovalDto> = {}): ApprovalDto {
  return {
    id: "ap-1",
    task_id: "task-1",
    task_run_id: "run-1",
    operation_type: "script_overwrite",
    target_object_type: "script",
    target_object_id: "sc-1",
    proposed_change_reference: "script_version:sv-2",
    status: "pending",
    approver_id: null,
    approval_comment: null,
    approval_date: "2027-01-01",
    reviewed_at: null,
    approved_at: null,
    destroyed_at: null,
    created_at: "2027-01-01T08:05:00Z",
    ...overrides,
  };
}

function makeAudit(overrides: Partial<AuditLogEntry> = {}): AuditLogEntry {
  return {
    id: "log-1",
    actor_type: "ai",
    actor_id: "client-1",
    action_type: "mcp.tool.outline_draft",
    resource_type: "mcp_tool",
    resource_id: "outline_draft",
    operation_status: "success",
    correlation_id: null,
    request_id: null,
    actor_source: "ai_mcp",
    reason: null,
    result_code: null,
    trace_id: null,
    created_at: "2027-01-01T08:02:00Z",
    ...overrides,
  };
}

function renderPage(initialEntry = "/ai") {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <MemoryRouter initialEntries={[initialEntry]}>
          <Routes>
            <Route path="/ai" element={<AiWorkbenchPage />} />
          </Routes>
        </MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.aiTaskList.mockResolvedValue(page([]));
  mocks.aiTaskGet.mockResolvedValue(makeTask());
  mocks.aiApprovalList.mockResolvedValue([]);
  mocks.aiApprovalGet.mockResolvedValue(makeApproval());
  mocks.aiApprovalDecide.mockResolvedValue(makeApproval({ status: "approved" }));
  mocks.aiApprovalCancel.mockResolvedValue(makeApproval({ status: "cancelled" }));
  mocks.auditLogList.mockResolvedValue(page([]));
  mocks.appHealthGet.mockResolvedValue({ checked_at: "2027-01-01T08:00:00Z", items: [] });
});

describe("AI 工作台框架", () => {
  it("默认渲染外部客户端页签与五页签，空态不填充假数据", async () => {
    renderPage();
    expect(await screen.findByRole("heading", { name: "AI 工作台" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "外部 AI 客户端" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "AI 服务商与模型" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "任务与调用记录" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "操作审批" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "AI 操作记录" })).toBeTruthy();
    expect(await screen.findByText("暂无已连接的外部 AI 客户端")).toBeTruthy();
  });

  it("URL ?tab=approvals 直接进入操作审批页签，今日 / 历史分组与审批卡渲染", async () => {
    mocks.aiApprovalList.mockResolvedValue([
      makeApproval(),
      makeApproval({ id: "ap-2", status: "approved", approval_comment: "通过" }),
    ]);
    renderPage("/ai?tab=approvals");

    expect(await screen.findByRole("button", { name: /今日审批记录/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: /历史审批记录/ })).toBeTruthy();
    await waitFor(() => {
      expect(screen.getAllByText("覆盖现有文案").length).toBe(2);
    });
    expect(screen.getAllByText("审批日期：2027-01-01").length).toBe(2);
  });

  it("任务页签渲染任务列表，点击行打开只读详情抽屉", async () => {
    mocks.aiTaskList.mockResolvedValue(page([makeTask(), makeTask({ id: "task-2", task_name: "整理素材清单" })]));
    renderPage("/ai?tab=tasks");

    expect(await screen.findByText("生成开场文案")).toBeTruthy();
    expect(screen.getByText("整理素材清单")).toBeTruthy();
    fireEvent.click(screen.getByText("生成开场文案"));

    expect(await screen.findByText("任务类型")).toBeTruthy();
    expect(screen.getAllByText("provider-a · model-x").length).toBeGreaterThanOrEqual(2);
  });

  it("审批抽屉：拒绝未填意见时不提交并提示；填写意见后提交拒绝决策", async () => {
    mocks.aiApprovalList.mockResolvedValue([makeApproval()]);
    renderPage("/ai?tab=approvals");

    fireEvent.click(await screen.findByText("覆盖现有文案"));
    expect(await screen.findByRole("button", { name: "拒绝" })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "拒绝" }));
    expect(await screen.findByText("拒绝 / 要求修改必须填写审批意见")).toBeTruthy();
    expect(mocks.aiApprovalDecide).not.toHaveBeenCalled();

    fireEvent.change(screen.getByPlaceholderText("填写审批意见；拒绝或要求修改时必填"), {
      target: { value: "方向不符，需要调整" },
    });
    fireEvent.click(screen.getByRole("button", { name: "拒绝" }));

    await waitFor(() => {
      expect(mocks.aiApprovalDecide).toHaveBeenCalledWith({
        id: "ap-1",
        decision: "reject",
        approver_id: null,
        comment: "方向不符，需要调整",
      });
    });
  });

  it("通过并执行：pending 审批可直接提交 approve 决策", async () => {
    mocks.aiApprovalList.mockResolvedValue([makeApproval()]);
    renderPage("/ai?tab=approvals");

    fireEvent.click(await screen.findByText("覆盖现有文案"));
    fireEvent.click(await screen.findByRole("button", { name: "通过并执行" }));

    await waitFor(() => {
      expect(mocks.aiApprovalDecide).toHaveBeenCalledWith({
        id: "ap-1",
        decision: "approve",
        approver_id: null,
        comment: null,
      });
    });
  });

  it("服务商页签为 P1 占位；操作记录页签渲染时间轴条目", async () => {
    mocks.auditLogList.mockImplementation((_page, resourceType) =>
      Promise.resolve(page(resourceType === "mcp_tool" ? [makeAudit()] : [])),
    );
    renderPage("/ai?tab=providers");
    expect(await screen.findByText("服务商与模型配置为 P1 范围")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "AI 操作记录" }));
    expect(await screen.findByText("mcp.tool.outline_draft")).toBeTruthy();
    expect(screen.getAllByText(/MCP 工具调用/).length).toBe(1);
  });
});
