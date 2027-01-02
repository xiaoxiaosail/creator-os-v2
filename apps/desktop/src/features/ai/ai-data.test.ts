import { describe, expect, it } from "vitest";
import {
  APPROVAL_STATUS_OPTIONS,
  APPROVAL_TERMINAL_STATUSES,
  canCancelApproval,
  canReviewApproval,
  canReviewTask,
  connectionLabel,
  fallbackText,
  isApprovalTerminal,
  operationTypeLabel,
  approvalGroupLabel,
  approvalStatusDefinition,
  taskStatusDefinition,
  taskTypeLabel,
  artifactReviewStatusDefinition,
} from "./ai-data";

describe("ai-data 展示映射（W4-09）", () => {
  it("任务状态：已知值映射文案与徽标，未注册 / 空值回退中性并保留原文案", () => {
    expect(taskStatusDefinition("pending_submit").label).toBe("待提交");
    expect(taskStatusDefinition("running").variant).toBe("primary");
    expect(taskStatusDefinition("failed").label).toBe("执行失败");
    expect(taskStatusDefinition("unknown_code").label).toBe("unknown_code");
    expect(taskStatusDefinition("unknown_code").variant).toBe("neutral");
    expect(taskStatusDefinition(null).label).toBe("—");
  });

  it("审批状态：六态映射，destroyed 仅审计可查口径保留", () => {
    expect(approvalStatusDefinition("pending").label).toBe("待审批");
    expect(approvalStatusDefinition("approved").variant).toBe("success");
    expect(approvalStatusDefinition("rejected").variant).toBe("danger");
    expect(approvalStatusDefinition("expired").label).toBe("已失效");
    expect(approvalStatusDefinition("cancelled").label).toBe("已取消");
    expect(approvalStatusDefinition("destroyed").label).toBe("已销毁");
    expect(APPROVAL_STATUS_OPTIONS.map((option) => option.value)).toEqual([
      "pending",
      "approved",
      "rejected",
      "expired",
      "cancelled",
      "destroyed",
    ]);
  });

  it("接入通道与动作类型：已知值中文映射，空值回退 —", () => {
    expect(connectionLabel("external_mcp")).toBe("外部 AI 客户端（MCP）");
    expect(connectionLabel("direct_api")).toBe("直接 API");
    expect(connectionLabel(null)).toBe("—");
    expect(operationTypeLabel("publish_execute")).toBe("执行发布相关操作");
    expect(operationTypeLabel("project_create")).toBe("创建内容项目");
    expect(operationTypeLabel("unknown_op")).toBe("unknown_op");
    expect(operationTypeLabel(undefined)).toBe("—");
  });

  it("审批动作可用性：仅 pending 可受理；pending / approved 可取消；终态不可再受理", () => {
    expect(canReviewApproval("pending")).toBe(true);
    expect(canReviewApproval("approved")).toBe(false);
    expect(canCancelApproval("pending")).toBe(true);
    expect(canCancelApproval("approved")).toBe(true);
    expect(canCancelApproval("rejected")).toBe(false);
    expect(isApprovalTerminal("rejected")).toBe(true);
    expect(isApprovalTerminal("expired")).toBe(true);
    expect(isApprovalTerminal("cancelled")).toBe(true);
    expect(isApprovalTerminal("destroyed")).toBe(true);
    expect(isApprovalTerminal("pending")).toBe(false);
    expect(APPROVAL_TERMINAL_STATUSES.has("pending")).toBe(false);
  });

  it("分组文案与空文本回退", () => {
    expect(approvalGroupLabel("today")).toBe("今日审批记录");
    expect(approvalGroupLabel("history")).toBe("历史审批记录");
    expect(fallbackText("  有内容 ")).toBe("有内容");
    expect(fallbackText(null)).toBe("—");
    expect(fallbackText("")).toBe("—");
  });
});

describe("ai-data 任务类型与产出物审核映射（W5-12）", () => {
  it("任务类型：已知类型中文映射，未注册码保留原文，空值回退 —", () => {
    expect(taskTypeLabel("deep_research")).toBe("选题研究");
    expect(taskTypeLabel("copywriting")).toBe("文案创作");
    expect(taskTypeLabel("content_scoring")).toBe("内容评分");
    expect(taskTypeLabel("unknown_type")).toBe("unknown_type");
    expect(taskTypeLabel(null)).toBe("—");
  });

  it("产物评审状态：pending / accepted / partial_accepted / rejected 映射，未注册回退中性", () => {
    expect(artifactReviewStatusDefinition("pending").label).toBe("待审核");
    expect(artifactReviewStatusDefinition("partial_accepted").label).toBe("部分接受");
    expect(artifactReviewStatusDefinition("rejected").variant).toBe("danger");
    expect(artifactReviewStatusDefinition("unknown").label).toBe("unknown");
    expect(artifactReviewStatusDefinition(null).label).toBe("—");
  });

  it("任务可受理审核：仅 pending_review；其他状态不展示受理入口", () => {
    expect(canReviewTask("pending_review")).toBe(true);
    expect(canReviewTask("accepted")).toBe(false);
    expect(canReviewTask("rejected")).toBe(false);
    expect(canReviewTask(null)).toBe(false);
  });
});
