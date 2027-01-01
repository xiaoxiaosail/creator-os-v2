import { useState } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Badge, Card, EmptyState, ErrorState, Select, TimeText } from "../../shared/ui";
import { ApprovalStatusBadge, TargetObjectBadge } from "./ai-badges";
import {
  AI_KEYS,
  APPROVAL_STATUS_OPTIONS,
  approvalGroupLabel,
  fallbackText,
  fetchApprovals,
  operationTypeLabel,
  type ApprovalDto,
  type ApprovalScope,
} from "./ai-data";
import { ApprovalDetailDrawer } from "./ApprovalDetailDrawer";

/**
 * 操作审批页签（docs/18 §4.2、docs/09 §3.3 今日 / 历史分组、§5.2 审批卡、docs/19 §7.1）：
 * 今日 / 历史分组切换 + 状态筛选；审批卡展示动作、目标对象、拟变更引用与状态；
 * 点击卡片打开审批详情抽屉受理。审批记录读取前由服务层做到期销毁兜底检查。
 */
export function ApprovalsPanel() {
  const [scope, setScope] = useState<ApprovalScope>("today");
  const [status, setStatus] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);

  const query = useIpcQuery(AI_KEYS.approvals(scope, status), () => fetchApprovals(scope, status), {
    refetchOnWindowFocus: false,
  });

  const records = query.data ?? [];
  const pendingCount = records.filter((record) => record.status === "pending").length;

  if (query.status === "pending") {
    return <Card><EmptyState title="加载中…" /></Card>;
  }

  if (query.isError) {
    return (
      <ErrorState
        message={describeError(query.error)}
        hint="审批列表加载失败，可重试。"
        retryable={isRetryableError(query.error)}
        onRetry={() => void query.refetch()}
      />
    );
  }

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          {(["today", "history"] as const).map((item) => (
            <button
              key={item}
              type="button"
              onClick={() => setScope(item)}
              className={
                scope === item
                  ? "rounded-md bg-primary-soft px-3 py-1.5 text-sm font-medium text-primary"
                  : "rounded-md px-3 py-1.5 text-sm text-secondary hover:bg-surface-2"
              }
            >
              {approvalGroupLabel(item)}
              {item === "today" && pendingCount > 0 ? (
                <Badge variant="warning" className="ml-1.5">
                  {pendingCount}
                </Badge>
              ) : null}
            </button>
          ))}
        </div>
        <Select
          aria-label="按审批状态筛选"
          className="w-44"
          clearable
          options={[{ value: "", label: "全部状态" }, ...APPROVAL_STATUS_OPTIONS]}
          value={status ?? ""}
          onChange={(value) => setStatus(value || null)}
          placeholder="全部状态"
        />
      </div>

      {records.length === 0 ? (
        <EmptyState
          title={scope === "today" ? "今日暂无待处理审批" : "历史审批记录为空"}
          description="AI 执行前操作需要审批时，记录将按审批日期分今日 / 历史展示；已销毁记录仅审计可查。"
        />
      ) : (
        <div className="flex flex-col gap-3">
          {records.map((record) => (
            <ApprovalCard key={record.id} record={record} onOpen={() => setSelectedId(record.id)} />
          ))}
        </div>
      )}

      {selectedId ? (
        <ApprovalDetailDrawer approvalId={selectedId} onClose={() => setSelectedId(null)} />
      ) : null}
    </div>
  );
}

function ApprovalCard({ record, onOpen }: { record: ApprovalDto; onOpen: () => void }) {
  return (
    <button
      type="button"
      onClick={onOpen}
      className="block w-full rounded-md border border-border bg-background p-4 text-left transition-colors hover:border-primary/40 hover:bg-surface-2/30"
    >
      <div className="flex items-center justify-between gap-3">
        <span className="text-sm font-medium text-foreground">
          {operationTypeLabel(record.operation_type)}
        </span>
        <ApprovalStatusBadge status={record.status} />
      </div>
      <div className="mt-2 flex flex-col gap-1.5">
        <TargetObjectBadge
          objectType={record.target_object_type}
          objectId={record.target_object_id}
        />
        <span className="text-sm text-secondary">
          拟变更引用：{fallbackText(record.proposed_change_reference)}
        </span>
      </div>
      <div className="mt-2 flex items-center justify-between text-xs text-muted-foreground">
        <span>审批日期：{fallbackText(record.approval_date)}</span>
        <TimeText date={record.created_at} absolute />
      </div>
      {record.approval_comment ? (
        <p className="mt-1.5 line-clamp-2 text-xs text-secondary">
          意见：{fallbackText(record.approval_comment)}
        </p>
      ) : null}
    </button>
  );
}
