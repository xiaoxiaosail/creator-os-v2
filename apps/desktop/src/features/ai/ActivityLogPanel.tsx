import { useMemo } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Card, EmptyState, ErrorState, Timeline, TimeText, type TimelineStatus } from "../../shared/ui";
import {
  ACTIVITY_LOG_RESOURCES,
  AI_KEYS,
  fallbackText,
  fetchActivityLogs,
  type AuditLogEntry,
} from "./ai-data";

/** 操作结果 → 时间线状态（与审计 OperationStatus 对齐：success / failure / denied）。 */
function timelineStatus(status: string | null | undefined): TimelineStatus {
  switch (status) {
    case "success":
      return "done";
    case "failure":
      return "error";
    case "denied":
      return "upcoming";
    default:
      return "upcoming";
  }
}

function resourceLabel(resourceType: string | null | undefined): string {
  const hit = ACTIVITY_LOG_RESOURCES.find((item) => item.value === resourceType);
  return hit?.label ?? fallbackText(resourceType);
}

/**
 * AI 操作记录页签（docs/18 §4.2、docs/19 §7.1 时间轴：工具调用 / 写入操作 / 审批 / 结果审核）：
 * 目前纳入审批记录（ai_approval）与 MCP 工具调用（mcp_tool）审计条目；
 * 其他写入 / 审核记录随后端审计命令扩展，不在前端编造条目。
 */
export function ActivityLogPanel() {
  const approvalQuery = useIpcQuery(
    AI_KEYS.activityLog("ai_approval"),
    () => fetchActivityLogs("ai_approval"),
    { refetchOnWindowFocus: false },
  );
  const toolQuery = useIpcQuery(
    AI_KEYS.activityLog("mcp_tool"),
    () => fetchActivityLogs("mcp_tool"),
    { refetchOnWindowFocus: false },
  );

  const items = useMemo(() => {
    const merged: AuditLogEntry[] = [
      ...(approvalQuery.data?.items ?? []),
      ...(toolQuery.data?.items ?? []),
    ];
    return merged.sort((a, b) => b.created_at.localeCompare(a.created_at));
  }, [approvalQuery.data, toolQuery.data]);

  const failedQuery = approvalQuery.isError ? approvalQuery : toolQuery.isError ? toolQuery : null;

  if (approvalQuery.status === "pending" || toolQuery.status === "pending") {
    return <Card><EmptyState title="加载中…" /></Card>;
  }

  if (failedQuery) {
    return (
      <ErrorState
        message={describeError(failedQuery.error)}
        hint="操作记录加载失败，可重试。"
        retryable={isRetryableError(failedQuery.error)}
        onRetry={() => void failedQuery.refetch()}
      />
    );
  }

  if (items.length === 0) {
    return (
      <EmptyState
        title="暂无 AI 操作记录"
        description="AI 工具调用、审批与写入操作记录将在此按时间倒序展示；历史记录可回溯查询。"
      />
    );
  }

  return (
    <Card>
      <Timeline
        items={items.map((entry) => ({
          id: entry.id,
          title: fallbackText(entry.action_type),
          description: (
            <span className="flex flex-col gap-0.5">
              <span>
                {resourceLabel(entry.resource_type)}
                {entry.resource_id ? ` · ${entry.resource_id}` : ""}
                {entry.actor_source ? ` · 来源 ${entry.actor_source}` : ""}
              </span>
              <span className="text-muted-foreground">
                <TimeText date={entry.created_at} absolute />
              </span>
            </span>
          ),
          status: timelineStatus(entry.operation_status),
        }))}
      />
    </Card>
  );
}
