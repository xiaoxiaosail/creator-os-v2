import { useMemo, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Button,
  EmptyState,
  ErrorState,
  Select,
  Skeleton,
  Table,
  Tabs,
  TimeText,
} from "../../shared/ui";
import type { ProjectDto } from "../../ipc/bindings";
import {
  fetchModels,
  fetchProjectOptions,
  fetchRuns,
  SCORING_KEYS,
  TARGET_TYPE_OPTIONS,
  targetTypeLabel,
  type ScoringRunDetailDto,
  type ScoringRunDto,
} from "../../features/scoring/scoring-data";
import { RunsTable } from "../../features/scoring/RunsTable";
import { RunDetailDrawer } from "../../features/scoring/RunDetailDrawer";
import { CompareDrawer } from "../../features/scoring/CompareDrawer";
import { AdjustRunDialog } from "../../features/scoring/AdjustRunDialog";
import {
  CategoryBadge,
  ModelStatusBadge,
  TagBadge,
} from "../../features/scoring/ScoringBadges";

type TabId = "models" | "runs";

const TAB_ITEMS: Array<{ id: TabId; label: string }> = [
  { id: "models", label: "模型目录" },
  { id: "runs", label: "评分记录" },
];

function normalizeTab(value: string | null): TabId {
  return value === "runs" ? "runs" : "models";
}

/** 模型目录面板：评分模型及启用状态（模型版本 / 维度配置详情待后端按版本读取命令开放）。 */
function ModelsPanel() {
  const modelsQuery = useIpcQuery(SCORING_KEYS.models(), fetchModels);

  if (modelsQuery.isPending) {
    return (
      <div className="flex flex-col gap-3" aria-label="评分模型加载中">
        <Skeleton lines={2} className="max-w-md" />
        <Skeleton variant="block" className="w-full" />
      </div>
    );
  }

  if (modelsQuery.isError) {
    return (
      <ErrorState
        code={modelsQuery.error.code}
        message={describeError(modelsQuery.error)}
        hint="评分模型加载失败，可重试。"
        retryable={isRetryableError(modelsQuery.error)}
        onRetry={() => void modelsQuery.refetch()}
      />
    );
  }

  return (
    <Table
      columns={[
        { key: "model_name", title: "模型名称", render: (model) => <span className="font-medium">{model.model_name}</span> },
        { key: "model_code", title: "编码", render: (model) => <span className="font-mono text-xs text-muted-foreground">{model.model_code}</span> },
        { key: "model_category", title: "类别", render: (model) => <CategoryBadge category={model.model_category} /> },
        { key: "status", title: "状态", render: (model) => <ModelStatusBadge status={model.status} /> },
        { key: "applicable_scope", title: "适用范围", render: (model) => <TagBadge label={model.applicable_scope} /> },
        {
          key: "description",
          title: "描述",
          render: (model) => <span className="line-clamp-2 text-muted-foreground">{model.description ?? "—"}</span>,
        },
        { key: "created_at", title: "创建时间", render: (model) => <TimeText date={model.created_at} absolute /> },
      ]}
      data={modelsQuery.data ?? []}
      rowKey={(model) => model.id}
      loading={false}
      empty={<EmptyState title="暂无评分模型" description="评分模型由后端配置；当前还没有可用的评分模型。" />}
    />
  );
}

/** 评分记录面板：按项目查看评分运行；跨项目汇总统计待后端命令开放。 */
function RunsPanel() {
  const [projectId, setProjectId] = useState<string | null>(null);
  const [targetType, setTargetType] = useState<string | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [adjustSource, setAdjustSource] = useState<ScoringRunDetailDto | null>(null);
  const [leftRunId, setLeftRunId] = useState<string | null>(null);
  const [rightRunId, setRightRunId] = useState<string | null>(null);
  const [compareOpen, setCompareOpen] = useState(false);

  const projectQuery = useIpcQuery(["scoring", "project-options"], fetchProjectOptions);
  const projectOptions = useMemo(
    () =>
      (projectQuery.data?.items ?? []).map((project: ProjectDto) => ({
        value: project.id,
        label: project.project_name,
      })),
    [projectQuery.data],
  );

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

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={projectOptions}
          value={projectId}
          onChange={setProjectId}
          clearable
          placeholder="选择项目"
          aria-label="按项目筛选评分记录"
          className="w-48"
        />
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

      {!projectId ? (
        <EmptyState
          title="选择项目后查看评分记录"
          description="评分记录按项目归属；跨项目的平均评分与维度分布统计待后端对应命令开放后再展示。"
        />
      ) : runsQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="评分记录加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : runsQuery.isError ? (
        <ErrorState
          code={runsQuery.error.code}
          message={describeError(runsQuery.error)}
          hint="评分记录加载失败，可重试。"
          retryable={isRetryableError(runsQuery.error)}
          onRetry={() => void runsQuery.refetch()}
        />
      ) : (
        <RunsTable
          runs={runs}
          loading={false}
          onSelect={(run: ScoringRunDto) => setSelectedRunId(run.id)}
          empty={
            <EmptyState title="该项目暂无评分记录" description="当前项目与筛选条件下还没有评分运行。" />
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
        onClose={() => setAdjustSource(null)}
        onSubmitted={() => {
          setAdjustSource(null);
          setSelectedRunId(null);
          void runsQuery.refetch();
        }}
      />
    </div>
  );
}

/**
 * 评分中心页面（docs/18 §2.2 `/scoring`、docs/03 §5.6）：
 * 模型目录与按项目的评分记录；评分明细、证据关联、对比与人工复评经抽屉完成。
 */
export function ScoringCenterPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const tab = normalizeTab(searchParams.get("tab"));

  const switchTab = (next: string) => {
    setSearchParams((prev) => {
      const params = new URLSearchParams(prev);
      params.set("tab", next);
      return params;
    });
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold text-foreground">评分中心</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          查看评分模型目录与各项目评分运行；评分与实际表现的相关性仅作统计关联，不代表因果关系。
        </p>
      </header>

      <Tabs items={TAB_ITEMS} value={tab} onChange={switchTab} aria-label="评分中心页签" />

      <div className="flex-1 overflow-y-auto">
        {tab === "models" ? <ModelsPanel /> : <RunsPanel />}
      </div>
    </section>
  );
}
