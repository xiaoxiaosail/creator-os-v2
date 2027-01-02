import { useMemo } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Drawer,
  EmptyState,
  ErrorState,
  ScoreDisplay,
  Skeleton,
  TimeText,
} from "../../shared/ui";
import type { ScoringItemDto, ScoringRunDetailDto } from "../../ipc/bindings";
import { compareRuns, SCORING_KEYS } from "./scoring-data";
import { EvaluationStatusBadge, MethodBadge } from "./ScoringBadges";

interface CompareDrawerProps {
  open: boolean;
  leftRunId: string | null;
  rightRunId: string | null;
  onClose: () => void;
}

interface MergedDimension {
  dimensionId: string;
  left: ScoringItemDto | undefined;
  right: ScoringItemDto | undefined;
}

function sideItems(detail: ScoringRunDetailDto): Map<string, ScoringItemDto> {
  return new Map(detail.items.map((item) => [item.dimension_id, item]));
}

function ScoreCell({ item }: { item: ScoringItemDto | undefined }) {
  if (!item || item.score == null) {
    return <span className="text-muted-foreground">—</span>;
  }
  return <span className="text-foreground">{item.score}</span>;
}

/**
 * 两次评分对比抽屉（docs/13 §5.4、docs/03 §4.9）：并排展示总分与维度得分差异；
 * 缺失维度显示 —，不按剩余维度重算；不同模型版本对比需结合版本标识查看。
 */
export function CompareDrawer({ open, leftRunId, rightRunId, onClose }: CompareDrawerProps) {
  const enabled = open && !!leftRunId && !!rightRunId;

  const compareQuery = useIpcQuery(
    SCORING_KEYS.compare(leftRunId ?? "", rightRunId ?? ""),
    () => compareRuns({ left_run_id: leftRunId as string, right_run_id: rightRunId as string }),
    { enabled },
  );

  const comparison = compareQuery.data ?? null;

  const mergedDimensions = useMemo<MergedDimension[]>(() => {
    if (!comparison) return [];
    const leftMap = sideItems(comparison.left);
    const rightMap = sideItems(comparison.right);
    const dimensionIds = Array.from(new Set([...leftMap.keys(), ...rightMap.keys()]));
    return dimensionIds.map((dimensionId) => ({
      dimensionId,
      left: leftMap.get(dimensionId),
      right: rightMap.get(dimensionId),
    }));
  }, [comparison]);

  return (
    <Drawer open={open} onClose={onClose} title="评分对比" width={560}>
      {compareQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="评分对比加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : compareQuery.isError ? (
        <ErrorState
          code={compareQuery.error.code}
          message={describeError(compareQuery.error)}
          hint="评分对比加载失败，可重试；两条记录需属于同一对象。"
          retryable={isRetryableError(compareQuery.error)}
          onRetry={() => void compareQuery.refetch()}
        />
      ) : !comparison ? (
        <EmptyState title="无可对比的评分" description="选择两条评分运行后查看差异。" />
      ) : (
        <div className="flex flex-col gap-4">
          <div className="grid grid-cols-2 gap-3">
            {[comparison.left, comparison.right].map((detail, index) => (
              <div key={detail.run.id} className="flex flex-col gap-2 rounded-md border border-border p-3">
                <div className="text-xs font-medium text-muted-foreground">
                  {index === 0 ? "评分 A" : "评分 B"}
                </div>
                <div className="flex items-center gap-2">
                  <EvaluationStatusBadge status={detail.run.evaluation_status} />
                  <MethodBadge method={detail.run.scoring_method} />
                </div>
                <ScoreDisplay score={detail.run.total_score} />
                <TimeText date={detail.run.created_at} absolute />
              </div>
            ))}
          </div>

          {mergedDimensions.length === 0 ? (
            <EmptyState title="暂无维度明细" description="两条评分运行均未产生维度得分。" />
          ) : (
            <table className="w-full text-xs">
              <thead>
                <tr className="text-muted-foreground">
                  <th className="text-left font-medium">维度</th>
                  <th className="text-right font-medium">评分 A</th>
                  <th className="text-right font-medium">评分 B</th>
                </tr>
              </thead>
              <tbody>
                {mergedDimensions.map((dimension) => (
                  <tr key={dimension.dimensionId} className="border-t border-border">
                    <td className="py-2 font-mono text-muted-foreground">{dimension.dimensionId}</td>
                    <td className="py-2 text-right">
                      <ScoreCell item={dimension.left} />
                    </td>
                    <td className="py-2 text-right">
                      <ScoreCell item={dimension.right} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}
    </Drawer>
  );
}
