import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../shared/api";
import { useIpcMutation } from "../../shared/hooks";
import { Button, Dialog, ScoreDisplay, useToast } from "../../shared/ui";
import type { ScoringRunDetailDto } from "../../ipc/bindings";
import {
  createScoringRun,
  SCORING_INVALIDATION_PREFIXES,
} from "./scoring-data";

interface AdjustRunDialogProps {
  source: ScoringRunDetailDto | null;
  onClose: () => void;
  onSubmitted: () => void;
}

/**
 * 人工复评对话框（docs/13 §5.4）：基于历史评分创建新的人工评分运行，`source_run_id`
 * 指向来源记录；原评分保留不被覆盖。
 *
 * 契约缺口（详见 feedback/W7-01.md）：评分明细 DTO 未暴露 dimension_code / 维度名称，
 * 前端无法在本对话框录入并执行调整后的维度得分；本次仅创建关联来源的待执行人工复评记录，
 * 维度打分执行待后端补维度编码字段后接入。
 */
export function AdjustRunDialog({ source, onClose, onSubmitted }: AdjustRunDialogProps) {
  const queryClient = useQueryClient();
  const toast = useToast();

  const createMutation = useIpcMutation(
    (vars: { source: ScoringRunDetailDto }) =>
      createScoringRun({
        project_id: vars.source.run.project_id,
        target_type: vars.source.run.target_type,
        target_id: vars.source.run.target_id,
        target_version_id: vars.source.run.target_version_id,
        model_version_id: vars.source.run.model_version_id,
        scoring_method: "rubric_manual",
        scored_by: null,
        source_run_id: vars.source.run.id,
      }),
    {
      invalidate: { queryClient, prefixes: SCORING_INVALIDATION_PREFIXES },
      onSuccess: () => {
        toast.success("已生成新的人工复评记录，原评分保留");
        onSubmitted();
      },
    },
  );

  const handleSubmit = () => {
    if (!source) return;
    createMutation.mutate(
      { source },
      {
        onError: (error) =>
          toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  return (
    <Dialog
      open={!!source}
      onClose={onClose}
      title="人工复评"
      description="基于所选评分运行创建一条新的人工评分记录；历史评分保留，不会被覆盖。"
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button type="button" onClick={handleSubmit} disabled={createMutation.isPending}>
            {createMutation.isPending ? "提交中…" : "创建人工复评"}
          </Button>
        </>
      }
    >
      {source ? (
        <div className="flex flex-col gap-3 text-sm">
          <div className="flex flex-col gap-1 rounded-md border border-border p-3 text-xs">
            <span className="text-muted-foreground">来源运行</span>
            <span className="font-mono text-foreground">{source.run.id}</span>
          </div>
          <div className="flex items-center gap-4 text-xs text-muted-foreground">
            <span>当前总分</span>
            <ScoreDisplay score={source.run.total_score} />
          </div>
          <p className="text-xs text-muted-foreground">
            维度得分的人工录入与执行待后端补充维度编码字段后接入；本次先创建关联来源的待执行人工复评记录。
          </p>
        </div>
      ) : null}
    </Dialog>
  );
}
