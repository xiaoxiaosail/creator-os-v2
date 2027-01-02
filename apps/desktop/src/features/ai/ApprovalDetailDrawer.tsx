import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Banner,
  Button,
  Dialog,
  Drawer,
  EmptyState,
  ErrorState,
  HelpText,
  Textarea,
  TimeText,
} from "../../shared/ui";
import { useToast } from "../../shared/ui";
import { ApprovalStatusBadge, TargetObjectBadge } from "./ai-badges";
import {
  AI_INVALIDATION_PREFIXES,
  AI_KEYS,
  cancelApproval,
  canCancelApproval,
  canReviewApproval,
  decideApproval,
  fallbackText,
  fetchApproval,
  operationTypeLabel,
} from "./ai-data";

interface ApprovalDetailDrawerProps {
  approvalId: string;
  onClose: () => void;
}

type Decision = "approve" | "reject" | "request_change";

function DetailField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="text-sm text-foreground">{children}</span>
    </div>
  );
}

/**
 * 审批详情抽屉（docs/09 §5.2 审批卡、§5.3 通过并执行、§5.4 取消审批、docs/19 §7.1 右列详情）：
 * 只读展示审批记录；pending 可通过并执行 / 拒绝 / 要求修改 / 取消；approved 未执行可取消；
 * 拒绝 / 要求修改必须填写意见；终态记录不展示受理操作。
 */
export function ApprovalDetailDrawer({ approvalId, onClose }: ApprovalDetailDrawerProps) {
  const queryClient = useQueryClient();
  const toast = useToast();

  const [comment, setComment] = useState("");
  const [commentError, setCommentError] = useState<string | null>(null);
  const [confirmCancelOpen, setConfirmCancelOpen] = useState(false);

  const detailQuery = useIpcQuery(AI_KEYS.approvalDetail(approvalId), () => fetchApproval(approvalId), {
    refetchOnWindowFocus: false,
  });

  const decideMutation = useIpcMutation(
    (vars: { decision: Decision; comment: string | null }) =>
      decideApproval({ id: approvalId, decision: vars.decision, comment: vars.comment }),
    {
      invalidate: { queryClient, prefixes: AI_INVALIDATION_PREFIXES },
      onSuccess: () => {
        toast.success("审批结果已提交");
        onClose();
      },
    },
  );

  const cancelMutation = useIpcMutation((id: string) => cancelApproval(id), {
    invalidate: { queryClient, prefixes: AI_INVALIDATION_PREFIXES },
    onSuccess: () => {
      toast.success("审批已取消");
      setConfirmCancelOpen(false);
      onClose();
    },
  });

  if (detailQuery.status === "pending") {
    return (
      <Drawer open onClose={onClose} title="审批详情" width={420}>
        <EmptyState title="加载中…" />
      </Drawer>
    );
  }

  if (detailQuery.isError) {
    return (
      <Drawer open onClose={onClose} title="审批详情" width={420}>
        <ErrorState
          message={describeError(detailQuery.error)}
          hint="审批详情加载失败，可重试。"
          retryable={isRetryableError(detailQuery.error)}
          onRetry={() => void detailQuery.refetch()}
        />
      </Drawer>
    );
  }

  const approval = detailQuery.data;
  const reviewable = canReviewApproval(approval.status);
  const cancellable = canCancelApproval(approval.status);
  const busy = decideMutation.isPending || cancelMutation.isPending;
  const mutationError = decideMutation.error ?? cancelMutation.error;
  const trimmedComment = comment.trim();

  function submitDecision(decision: Decision) {
    if (decision !== "approve" && !trimmedComment) {
      setCommentError("拒绝 / 要求修改必须填写审批意见");
      return;
    }
    setCommentError(null);
    decideMutation.mutate({
      decision,
      comment: decision === "approve" ? trimmedComment || null : trimmedComment,
    });
  }

  return (
    <Drawer
      open
      onClose={onClose}
      title="审批详情"
      width={440}
      footer={
        reviewable ? (
          <div className="flex flex-wrap items-center justify-end gap-2">
            {cancellable ? (
              <Button
                variant="secondary"
                disabled={busy}
                onClick={() => setConfirmCancelOpen(true)}
              >
                取消审批
              </Button>
            ) : null}
            <Button
              variant="secondary"
              disabled={busy}
              onClick={() => submitDecision("request_change")}
            >
              要求修改
            </Button>
            <Button variant="danger" disabled={busy} onClick={() => submitDecision("reject")}>
              拒绝
            </Button>
            <Button
              variant="primary"
              loading={decideMutation.isPending}
              disabled={busy}
              onClick={() => submitDecision("approve")}
            >
              通过并执行
            </Button>
          </div>
        ) : cancellable ? (
          <div className="flex items-center justify-end gap-2">
            <Button
              variant="secondary"
              disabled={cancelMutation.isPending}
              onClick={() => setConfirmCancelOpen(true)}
            >
              取消审批
            </Button>
            <Button variant="secondary" onClick={onClose}>
              关闭
            </Button>
          </div>
        ) : (
          <Button variant="secondary" onClick={onClose}>
            关闭
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-4">
        <div className="flex items-center justify-between gap-3">
          <span className="text-base font-medium text-foreground">
            {operationTypeLabel(approval.operation_type)}
          </span>
          <ApprovalStatusBadge status={approval.status} />
        </div>

        {mutationError ? (
          <Banner
            type="danger"
            title="操作未提交"
            description={describeError(mutationError)}
          />
        ) : null}

        <TargetObjectBadge
          objectType={approval.target_object_type}
          objectId={approval.target_object_id}
        />

        <div className="grid grid-cols-2 gap-3">
          <DetailField label="关联任务 ID">{fallbackText(approval.task_id)}</DetailField>
          <DetailField label="任务运行 ID">{fallbackText(approval.task_run_id)}</DetailField>
          <DetailField label="审批日期">{fallbackText(approval.approval_date)}</DetailField>
          <DetailField label="审批人 ID">{fallbackText(approval.approver_id)}</DetailField>
          <DetailField label="审核时间">
            <TimeText date={approval.reviewed_at} absolute />
          </DetailField>
          <DetailField label="通过时间">
            <TimeText date={approval.approved_at} absolute />
          </DetailField>
          <DetailField label="销毁时间">
            <TimeText date={approval.destroyed_at} absolute />
          </DetailField>
          <DetailField label="创建时间">
            <TimeText date={approval.created_at} absolute />
          </DetailField>
        </div>

        <DetailField label="拟变更引用">
          <span className="whitespace-pre-wrap">{fallbackText(approval.proposed_change_reference)}</span>
        </DetailField>

        {approval.approval_comment ? (
          <DetailField label="审批意见">
            <span className="whitespace-pre-wrap">{fallbackText(approval.approval_comment)}</span>
          </DetailField>
        ) : null}

        {reviewable ? (
          <div className="flex flex-col gap-1.5">
            <span className="text-xs text-muted-foreground">本次审批意见（拒绝 / 要求修改必填）</span>
            <Textarea
              rows={3}
              value={comment}
              maxLength={1000}
              showCount
              error={commentError != null}
              placeholder="填写审批意见；拒绝或要求修改时必填"
              onChange={(event) => {
                setComment(event.target.value);
                if (commentError) setCommentError(null);
              }}
            />
            {commentError ? <HelpText error text={commentError} /> : null}
          </div>
        ) : null}

        <p className="text-xs text-muted-foreground">
          差异对比、影响范围、是否可撤销、触发原因与发起者由服务层组合返回；当前记录未提供时展示 —，不在前端推断。
        </p>
      </div>

      <Dialog
        open={confirmCancelOpen}
        onClose={() => setConfirmCancelOpen(false)}
        title="取消该审批？"
        description="取消后该审批记录不再受理；关联任务进入终态或发起者撤回时同样会触发取消。"
        size="sm"
        footer={
          <>
            <Button variant="secondary" disabled={cancelMutation.isPending} onClick={() => setConfirmCancelOpen(false)}>
              保留审批
            </Button>
            <Button
              variant="danger"
              loading={cancelMutation.isPending}
              onClick={() => cancelMutation.mutate(approval.id)}
            >
              确认取消
            </Button>
          </>
        }
      >
        <p className="text-sm text-secondary">审批动作：{operationTypeLabel(approval.operation_type)}</p>
      </Dialog>
    </Drawer>
  );
}
