import { useMemo } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Drawer,
  EmptyState,
  ErrorState,
  Skeleton,
  TimeText,
} from "../../shared/ui";
import type { PredictionResultDto, PredictionRunDetailDto } from "./prediction-data";
import {
  compareRuns,
  formatInterval,
  formatNumber,
  PREDICTION_KEYS,
} from "./prediction-data";
import { PredictionStatusBadge, ScenarioBadge, TargetTypeBadge } from "./PredictionBadges";

interface CompareDrawerProps {
  open: boolean;
  leftRunId: string | null;
  rightRunId: string | null;
  onClose: () => void;
}

interface MergedResult {
  key: string;
  metricCode: string;
  scenarioType: string;
  left: PredictionResultDto | undefined;
  right: PredictionResultDto | undefined;
}

function resultKey(result: PredictionResultDto): string {
  return `${result.metric_code}::${result.scenario_type}`;
}

function sideResults(detail: PredictionRunDetailDto): Map<string, PredictionResultDto> {
  return new Map(detail.results.map((result) => [resultKey(result), result]));
}

function ValueCell({ result }: { result: PredictionResultDto | undefined }) {
  if (!result) return <span className="text-muted-foreground">—</span>;
  const predicted = formatNumber(result.predicted_value);
  return predicted ?? <span className="text-muted-foreground">—</span>;
}

function IntervalCell({ result }: { result: PredictionResultDto | undefined }) {
  if (!result) return <span className="text-muted-foreground">—</span>;
  const interval = formatInterval(result.lower_bound, result.upper_bound);
  return interval ?? <span className="text-muted-foreground">—</span>;
}

/**
 * 两次预测对比抽屉（docs/14 §7.4、docs/03 §4.10）：并排展示两条运行的指标预测值与区间；
 * 缺失指标显示 —，不填 0；不同模型版本对比需结合版本标识查看。
 */
export function CompareDrawer({ open, leftRunId, rightRunId, onClose }: CompareDrawerProps) {
  const enabled = open && !!leftRunId && !!rightRunId;

  const compareQuery = useIpcQuery(
    PREDICTION_KEYS.compare(leftRunId ?? "", rightRunId ?? ""),
    () => compareRuns({ left_run_id: leftRunId as string, right_run_id: rightRunId as string }),
    { enabled },
  );

  const comparison = compareQuery.data ?? null;

  const mergedResults = useMemo<MergedResult[]>(() => {
    if (!comparison) return [];
    const leftMap = sideResults(comparison.left);
    const rightMap = sideResults(comparison.right);
    const keys = Array.from(new Set([...leftMap.keys(), ...rightMap.keys()]));
    return keys.map((key) => {
      const left = leftMap.get(key);
      const right = rightMap.get(key);
      const anchor = left ?? right;
      return {
        key,
        metricCode: anchor?.metric_code ?? key,
        scenarioType: anchor?.scenario_type ?? "",
        left,
        right,
      };
    });
  }, [comparison]);

  return (
    <Drawer open={open} onClose={onClose} title="预测对比" width={560}>
      {compareQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="预测对比加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : compareQuery.isError ? (
        <ErrorState
          code={compareQuery.error.code}
          message={describeError(compareQuery.error)}
          hint="预测对比加载失败，可重试；两条记录需属于同一对象。"
          retryable={isRetryableError(compareQuery.error)}
          onRetry={() => void compareQuery.refetch()}
        />
      ) : !comparison ? (
        <EmptyState title="无可对比的预测" description="选择两条预测运行后查看差异。" />
      ) : (
        <div className="flex flex-col gap-4">
          <div className="grid grid-cols-2 gap-3">
            {[comparison.left, comparison.right].map((detail, index) => (
              <div key={detail.run.id} className="flex flex-col gap-2 rounded-md border border-border p-3">
                <div className="text-xs font-medium text-muted-foreground">
                  {index === 0 ? "预测 A" : "预测 B"}
                </div>
                <div className="flex items-center gap-2">
                  <PredictionStatusBadge status={detail.run.prediction_status} />
                  <TargetTypeBadge type={detail.run.target_type} />
                </div>
                <div className="font-mono text-xs text-muted-foreground">
                  模型版本 {detail.run.prediction_model_version_id}
                </div>
                <TimeText date={detail.run.prediction_time} absolute />
              </div>
            ))}
          </div>

          {mergedResults.length === 0 ? (
            <EmptyState title="暂无指标结果" description="两条预测运行均未产生指标结果。" />
          ) : (
            <table className="w-full text-xs">
              <thead>
                <tr className="text-muted-foreground">
                  <th className="text-left font-medium">指标</th>
                  <th className="text-left font-medium">情景</th>
                  <th className="text-right font-medium">预测 A</th>
                  <th className="text-right font-medium">预测 B</th>
                  <th className="text-right font-medium">A 区间</th>
                  <th className="text-right font-medium">B 区间</th>
                </tr>
              </thead>
              <tbody>
                {mergedResults.map((result) => (
                  <tr key={result.key} className="border-t border-border">
                    <td className="py-2 font-mono text-muted-foreground">{result.metricCode}</td>
                    <td className="py-2">
                      <ScenarioBadge scenario={result.scenarioType} />
                    </td>
                    <td className="py-2 text-right">
                      <ValueCell result={result.left} />
                    </td>
                    <td className="py-2 text-right">
                      <ValueCell result={result.right} />
                    </td>
                    <td className="py-2 text-right">
                      <IntervalCell result={result.left} />
                    </td>
                    <td className="py-2 text-right">
                      <IntervalCell result={result.right} />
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
