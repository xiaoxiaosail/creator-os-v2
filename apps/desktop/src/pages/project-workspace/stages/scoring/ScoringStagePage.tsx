import { useState } from "react";
import { useParams } from "react-router-dom";
import { describeError, isRetryableError } from "../../../../shared/api";
import { useIpcQuery } from "../../../../shared/hooks";
import { Button, EmptyState, ErrorState, Select, Skeleton } from "../../../../shared/ui";
import {
  fetchRuns,
  SCORING_KEYS,
  TARGET_TYPE_OPTIONS,
  targetTypeLabel,
  type ScoringRunDetailDto,
  type ScoringRunDto,
} from "../../../../features/scoring/scoring-data";
import { RunsTable } from "../../../../features/scoring/RunsTable";
import { RunDetailDrawer } from "../../../../features/scoring/RunDetailDrawer";
import { CompareDrawer } from "../../../../features/scoring/CompareDrawer";
import { AdjustRunDialog } from "../../../../features/scoring/AdjustRunDialog";

/**
 * 项目工作台 · 评分阶段（docs/03 §4.9、docs/13 §5、docs/18 §3.1）：
 * 本项目评分运行列表、维度明细与证据关联、两次评分对比、人工复评生成新记录（不覆盖原记录）。
 * 缺失维度总分显示 —，不填 0；模型 / 对象名称等未暴露字段不展示。
 */
export function ScoringStagePage() {
  const { projectId } = useParams<{ projectId: string }>();

  const [targetType, setTargetType] = useState<string | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [adjustSource, setAdjustSource] = useState<ScoringRunDetailDto | null>(null);
  const [leftRunId, setLeftRunId] = useState<string | null>(null);
  const [rightRunId, setRightRunId] = useState<string | null>(null);
  const [compareOpen, setCompareOpen] = useState(false);

  const runsQuery = useIpcQuery(
    SCORING_KEYS.runs({ projectId: projectId ?? "", targetType, targetId: null }),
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
    label: `${targetTypeLabel(run.target_type)} · ${run.created_at}`,
  }));
  const canCompare = !!leftRunId && !!rightRunId && leftRunId !== rightRunId;

  const handleSelect = (run: ScoringRunDto) => {
    setSelectedRunId(run.id);
  };

  const closeAdjust = () => setAdjustSource(null);

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold text-foreground">评分阶段</h1>
          <p className="max-w-3xl text-sm text-muted-foreground">
            查看本项目各对象的评分运行、维度明细与证据关联；人工复评生成新记录，历史评分保留不覆盖。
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
          placeholder="对比评分 A"
          aria-label="选择对比评分 A"
          className="w-48"
        />
        <Select
          options={compareOptions}
          value={rightRunId}
          onChange={setRightRunId}
          clearable
          placeholder="对比评分 B"
          aria-label="选择对比评分 B"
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
        <div className="flex flex-col gap-3" aria-label="评分记录加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : runsQuery.isError ? (
        <ErrorState
          code={runsQuery.error.code}
          message={describeError(runsQuery.error)}
          hint="评分记录加载失败，可重试；若项目已归档请返回项目列表。"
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
              title="本项目还没有评分记录"
              description="评分运行由评分流程产生；当前对象类型筛选下暂无记录，可调整筛选条件后查看。"
            />
          }
        />
      )}

      <RunDetailDrawer
        runId={selectedRunId}
        onClose={() => setSelectedRunId(null)}
        onAdjust={(detail) => setAdjustSource(detail)}
      />
      <CompareDrawer
        open={compareOpen && canCompare}
        leftRunId={leftRunId}
        rightRunId={rightRunId}
        onClose={() => setCompareOpen(false)}
      />
      <AdjustRunDialog
        source={adjustSource}
        onClose={closeAdjust}
        onSubmitted={() => {
          closeAdjust();
          setSelectedRunId(null);
          void runsQuery.refetch();
        }}
      />
    </section>
  );
}
