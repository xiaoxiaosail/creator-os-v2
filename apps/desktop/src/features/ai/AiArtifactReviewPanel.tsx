import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../shared/api";
import { useIpcMutation } from "../../shared/hooks";
import { Badge, Banner, Button, HelpText, Textarea } from "../../shared/ui";
import { useToast } from "../../shared/ui";
import {
  AI_INVALIDATION_PREFIXES,
  REVIEW_ACTION_OPTIONS,
  artifactReviewStatusDefinition,
  canReviewTask,
  fallbackText,
  reviewDecide,
  reviewWriteback,
  taskTypeLabel,
  type AiTaskDto,
  type ReviewDecisionDto,
  type WritebackOutcomeDto,
} from "./ai-data";

type ReviewAction = "accepted" | "partial_accepted" | "rejected";

interface AiArtifactReviewPanelProps {
  task: AiTaskDto;
  /** 审核结论提交成功后回调（调用方刷新任务详情 / 列表）。 */
  onReviewed?: () => void;
}

/**
 * AI 产出物审核面板（W5-12、docs/05 §8.6 产出物审核、§8.8 冲突处理、docs/12 §2.2/§5）：
 * 展示任务输入与产出占位；支持接受 / 部分接受 / 拒绝，拒绝原因必填；审核通过后经
 * `ai_task_review_writeback` 写回业务对象并生成不可变新版本，不覆盖原稿 / 历史版本。
 *
 * 数据口径：产物正文、变更块、并排差异与基准版本绑定当前未由任务 DTO / 命令暴露，
 * 面板缺失项展示 —，不伪造产出、评分或冲突结论；版本一致性冲突由服务端校验后返回。
 *
 * 富文本口径（W0-2027-01-02-02 §一）：产出以纯文本展示，不渲染未清洗 HTML / 模型输出；
 * 写回内容经后端权威清洗出口，前端不做 HTML 注入。
 */
export function AiArtifactReviewPanel({ task, onReviewed }: AiArtifactReviewPanelProps) {
  const queryClient = useQueryClient();
  const toast = useToast();

  const [action, setAction] = useState<ReviewAction | null>(null);
  const [comment, setComment] = useState("");
  const [commentError, setCommentError] = useState<string | null>(null);
  const [result, setResult] = useState<ReviewDecisionDto | null>(null);
  const [outcome, setOutcome] = useState<WritebackOutcomeDto | null>(null);

  const reviewable = canReviewTask(task.task_status);
  const trimmedComment = comment.trim();

  const decideMutation = useIpcMutation(async (payload: { action: ReviewAction; comment: string | null }) =>
    reviewDecide({
      task_id: task.id,
      run_id: null,
      artifact_id: null,
      action: payload.action,
      reviewer_id: null,
      comment: payload.comment,
      accepted_items: [],
    }), {
    invalidate: { queryClient, prefixes: AI_INVALIDATION_PREFIXES },
    onSuccess: (decision) => {
      setResult(decision);
      toast.success("审核结论已提交");
      onReviewed?.();
    },
  });

  const writebackMutation = useIpcMutation((taskId: string) => reviewWriteback(taskId), {
    invalidate: { queryClient, prefixes: AI_INVALIDATION_PREFIXES },
    onSuccess: (writeback) => {
      setOutcome(writeback);
      toast.success("已写回并生成新版本");
      onReviewed?.();
    },
  });

  const busy = decideMutation.isPending || writebackMutation.isPending;
  const decideError = decideMutation.error;
  const writebackError = writebackMutation.error;

  const reviewAccepted =
    result != null &&
    (result.approval_status === "accepted" || result.approval_status === "partial_accepted");

  function submitDecision() {
    if (!action) return;
    if (action === "rejected" && !trimmedComment) {
      setCommentError("拒绝时必须填写原因");
      return;
    }
    setCommentError(null);
    decideMutation.mutate({
      action,
      comment: action === "rejected" ? trimmedComment : trimmedComment || null,
    });
  }

  return (
    <div className="flex flex-col gap-4 rounded-md border border-border p-4">
      <div className="flex items-center justify-between gap-3">
        <span className="text-base font-medium text-foreground">产出物审核</span>
        <Badge variant={artifactReviewStatusDefinition(result?.artifact_review_status ?? task.task_status).variant}>
          {artifactReviewStatusDefinition(result?.artifact_review_status ?? task.task_status).label}
        </Badge>
      </div>

      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">任务类型</span>
          <span className="text-sm text-foreground">{taskTypeLabel(task.task_type)}</span>
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">目标对象</span>
          <span className="text-sm text-foreground">
            {fallbackText(task.source_object_type)}
            {task.source_object_id ? ` · ${task.source_object_id}` : null}
          </span>
        </div>
      </div>

      <div className="flex flex-col gap-1.5">
        <span className="text-xs text-muted-foreground">任务要求</span>
        <span className="whitespace-pre-wrap text-sm text-foreground">{fallbackText(task.input_summary)}</span>
      </div>

      <div className="flex flex-col gap-2 rounded-md bg-surface-2 p-3">
        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">格式化产出</span>
          <span className="text-sm text-muted-foreground">—</span>
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">原文对比（当前版本 / AI 建议）</span>
          <span className="text-sm text-muted-foreground">—</span>
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">冲突提示</span>
          <span className="text-sm text-secondary">
            基准版本一致性由服务端校验；版本不一致时保持待审核并返回错误，不静默覆盖原稿。
          </span>
        </div>
      </div>

      {decideError ? (
        <Banner type="danger" title="审核结论未提交" description={describeError(decideError)} />
      ) : null}

      {reviewable && !result ? (
        <>
          <div className="flex flex-col gap-1.5">
            <span className="text-xs text-muted-foreground">审核结论</span>
            <div className="flex flex-wrap gap-2">
              {REVIEW_ACTION_OPTIONS.map((option) => (
                <Button
                  key={option.value}
                  variant={action === option.value ? "primary" : "secondary"}
                  disabled={busy}
                  onClick={() => {
                    setAction(option.value as ReviewAction);
                    if (commentError) setCommentError(null);
                  }}
                >
                  {option.label}
                </Button>
              ))}
            </div>
          </div>

          <div className="flex flex-col gap-1.5">
            <span className="text-xs text-muted-foreground">
              {action === "rejected" ? "拒绝原因（必填）" : "审核意见（可选）"}
            </span>
            <Textarea
              rows={3}
              value={comment}
              maxLength={1000}
              showCount
              error={commentError != null}
              placeholder="不符合事实 / 风格不符 / 过于冗长 / 结构不合适 / 其他，可补充说明。"
              onChange={(event) => {
                setComment(event.target.value);
                if (commentError) setCommentError(null);
              }}
            />
            {commentError ? <HelpText error text={commentError} /> : null}
          </div>

          <div className="flex justify-end">
            <Button
              variant="primary"
              loading={decideMutation.isPending}
              disabled={busy || !action}
              onClick={submitDecision}
            >
              提交审核结论
            </Button>
          </div>
        </>
      ) : null}

      {result ? (
        <div className="flex flex-col gap-3">
          <Banner
            type={result.approval_status === "rejected" ? "danger" : "success"}
            title={artifactReviewStatusDefinition(result.artifact_review_status).label}
            description={fallbackText(result.review_comment)}
          />

          {reviewAccepted && !outcome ? (
            <div className="flex flex-col gap-2">
              {writebackError ? (
                <Banner type="danger" title="写回失败" description={describeError(writebackError)} />
              ) : null}
              <p className="text-xs text-muted-foreground">
                写回将生成不可变新版本，原稿与历史版本保留；高风险操作另需执行前审批。
              </p>
              <div className="flex justify-end">
                <Button
                  variant="primary"
                  loading={writebackMutation.isPending}
                  disabled={busy}
                  onClick={() => writebackMutation.mutate(task.id)}
                >
                  写回生成新版本
                </Button>
              </div>
            </div>
          ) : null}

          {outcome ? (
            <Banner
              type="success"
              title="新版本已生成"
              description={`${fallbackText(outcome.target_object_type)} · 版本 v${outcome.new_version_number}`}
            />
          ) : null}
        </div>
      ) : null}

      {!reviewable && !result ? (
        <p className="text-xs text-muted-foreground">
          任务当前状态不可受理审核；终态结论与写回结果以任务记录为准。
        </p>
      ) : null}
    </div>
  );
}
