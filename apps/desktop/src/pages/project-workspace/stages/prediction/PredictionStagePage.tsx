import { useState } from "react";
import { useParams } from "react-router-dom";
import { describeError, isRetryableError } from "../../../../shared/api";
import { useIpcQuery } from "../../../../shared/hooks";
import { Button, EmptyState, ErrorState, Select, Skeleton } from "../../../../shared/ui";
import {
  fetchRuns,
  PREDICTION_KEYS,
  TARGET_TYPE_OPTIONS,
  targetTypeLabel,
  type PredictionRunDto,
} from "../../../../features/prediction/prediction-data";
import { RunsTable } from "../../../../features/prediction/RunsTable";
import { RunDetailDrawer } from "../../../../features/prediction/RunDetailDrawer";
import { CompareDrawer } from "../../../../features/prediction/CompareDrawer";

/**
 * 项目工作台 · 预测阶段（docs/03 §4.10、docs/14、docs/18 §3.1）：
 * 本项目预测运行列表、三情景结果与区间、特征快照、误差记录与两次预测对比。
 * 缺失值显示 —，不填 0；无校准不显示概率 / 置信度；模型 / 对象名称等未暴露字段不展示。
 */
export function PredictionStagePage() {
  const { projectId } = useParams<{ projectId: string }>();

  const [targetType, setTargetType] = useState<string | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [leftRunId, setLeftRunId] = useState<string | null>(null);
  const [rightRunId, setRightRunId] = useState<string | null>(null);
  const [compareOpen, setCompareOpen] = useState(false);

  const runsQuery = useIpcQuery(
    PREDICTION_KEYS.runs({ projectId: projectId ?? "", targetType, targetId: null }),
    () =>
      fetchRuns({
        project_id: projectId as string,
        target_type: targetType,
        target_id: null,
      }),
    { enabled: !!projectId },
  );

  const runs = runsQuery.data ?? [];

  const compareOptions = runs.map((run) => ({
    value: run.id,
    label: `${targetTypeLabel(run.target_type)} · ${run.prediction_time}`,
  }));
  const canCompare = !!leftRunId && !!rightRunId && leftRunId !== rightRunId;

  const handleSelect = (run: PredictionRunDto) => {
    setSelectedRunId(run.id);
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold text-foreground">预测阶段</h1>
          <p className="max-w-3xl text-sm text-muted-foreground">
            查看本项目各对象的预测运行、三情景结果、区间与误差记录；历史预测保留不覆盖。
          </p>
        </div>
      </header>

      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={TARGET_TYPE_OPTIONS}
          value={targetType}
          onChange={setTargetType}
          clearable
          placeholder="全部对象类型"
          aria-label="按对象类型筛选"
          className="w-36"
        />
        <Select
          options={compareOptions}
          value={leftRunId}
          onChange={setLeftRunId}
          clearable
          placeholder="对比预测 A"
          aria-label="选择对比预测 A"
          className="w-48"
        />
        <Select
          options={compareOptions}
          value={rightRunId}
          onChange={setRightRunId}
          clearable
          placeholder="对比预测 B"
          aria-label="选择对比预测 B"
          className="w-48"
        />
        <Button
          type="button"
          variant="secondary"
          disabled={!canCompare}
          onClick={() => setCompareOpen(true)}
        >
          对比所选
        </Button>
      </div>

      {runsQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="预测记录加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : runsQuery.isError ? (
        <ErrorState
          code={runsQuery.error.code}
          message={describeError(runsQuery.error)}
          hint="预测记录加载失败，可重试；若项目已归档请返回项目列表。"
          retryable={isRetryableError(runsQuery.error)}
          onRetry={() => void runsQuery.refetch()}
        />
      ) : (
        <RunsTable
          runs={runs}
          loading={false}
          onSelect={handleSelect}
          empty={
            <EmptyState
              title="本项目还没有预测记录"
              description="预测运行由预测流程产生；当前对象类型筛选下暂无记录，可调整筛选条件后查看。"
            />
          }
        />
      )}

      <RunDetailDrawer runId={selectedRunId} onClose={() => setSelectedRunId(null)} />
      <CompareDrawer
        open={compareOpen && canCompare}
        leftRunId={leftRunId}
        rightRunId={rightRunId}
        onClose={() => setCompareOpen(false)}
      />
    </section>
  );
}
