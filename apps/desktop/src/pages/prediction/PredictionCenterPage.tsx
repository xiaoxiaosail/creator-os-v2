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
  PREDICTION_KEYS,
  TARGET_TYPE_OPTIONS,
  targetTypeLabel,
  type PredictionModelDetailDto,
  type PredictionRunDto,
} from "../../features/prediction/prediction-data";
import { RunsTable } from "../../features/prediction/RunsTable";
import { RunDetailDrawer } from "../../features/prediction/RunDetailDrawer";
import { CompareDrawer } from "../../features/prediction/CompareDrawer";
import { ModelVersionStatusBadge, TagBadge } from "../../features/prediction/PredictionBadges";

type TabId = "models" | "runs";

const TAB_ITEMS: Array<{ id: TabId; label: string }> = [
  { id: "models", label: "模型目录" },
  { id: "runs", label: "预测记录" },
];

function normalizeTab(value: string | null): TabId {
  return value === "runs" ? "runs" : "models";
}

/** 模型目录面板：预测模型及其版本（校准记录 / 模型实验查询命令未暴露，待后端开放后展示）。 */
function ModelsPanel() {
  const modelsQuery = useIpcQuery(PREDICTION_KEYS.models(), fetchModels);

  if (modelsQuery.isPending) {
    return (
      <div className="flex flex-col gap-3" aria-label="预测模型加载中">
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
        hint="预测模型加载失败，可重试。"
        retryable={isRetryableError(modelsQuery.error)}
        onRetry={() => void modelsQuery.refetch()}
      />
    );
  }

  return (
    <Table<PredictionModelDetailDto>
      columns={[
        {
          key: "model_name",
          title: "模型名称",
          render: (entry) => <span className="font-medium">{entry.model.model_name}</span>,
        },
        {
          key: "model_code",
          title: "编码",
          render: (entry) => (
            <span className="font-mono text-xs text-muted-foreground">{entry.model.model_code}</span>
          ),
        },
        {
          key: "model_type",
          title: "类型",
          render: (entry) => <TagBadge label={entry.model.model_type} />,
        },
        {
          key: "platform_id",
          title: "平台",
          render: (entry) => <TagBadge label={entry.model.platform_id} />,
        },
        {
          key: "status",
          title: "状态",
          render: (entry) => <TagBadge label={entry.model.status} />,
        },
        {
          key: "versions",
          title: "模型版本",
          render: (entry) =>
            entry.versions.length === 0 ? (
              <span className="text-muted-foreground">—</span>
            ) : (
              <ul className="flex flex-col gap-1.5">
                {entry.versions.map((version) => (
                  <li key={version.id} className="flex flex-col gap-0.5 text-xs">
                    <div className="flex items-center gap-2">
                      <span className="font-medium">v{version.version_number}</span>
                      <ModelVersionStatusBadge status={version.version_status} />
                    </div>
                    <span className="text-muted-foreground">
                      {version.algorithm_type} · schema {version.feature_schema_version}
                    </span>
                    <TimeText date={version.created_at} absolute />
                  </li>
                ))}
              </ul>
            ),
        },
        {
          key: "description",
          title: "描述",
          render: (entry) => (
            <span className="line-clamp-2 text-muted-foreground">
              {entry.model.description ?? "—"}
            </span>
          ),
        },
      ]}
      data={modelsQuery.data ?? []}
      rowKey={(entry) => entry.model.id}
      loading={false}
      empty={
        <EmptyState
          title="暂无预测模型"
          description="预测模型由后端配置；当前还没有可用的预测模型。校准记录与模型实验待对应命令开放后展示。"
        />
      }
    />
  );
}

/** 预测记录面板：按项目查看预测运行；跨项目汇总误差 / 区间覆盖率待后端命令开放。 */
function RunsPanel() {
  const [projectId, setProjectId] = useState<string | null>(null);
  const [targetType, setTargetType] = useState<string | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [leftRunId, setLeftRunId] = useState<string | null>(null);
  const [rightRunId, setRightRunId] = useState<string | null>(null);
  const [compareOpen, setCompareOpen] = useState(false);

  const projectQuery = useIpcQuery(["prediction", "project-options"], fetchProjectOptions);
  const projectOptions = useMemo(
    () =>
      (projectQuery.data?.items ?? []).map((project: ProjectDto) => ({
        value: project.id,
        label: project.project_name,
      })),
    [projectQuery.data],
  );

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

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={projectOptions}
          value={projectId}
          onChange={setProjectId}
          clearable
          placeholder="选择项目"
          aria-label="按项目筛选预测记录"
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

      {!projectId ? (
        <EmptyState
          title="选择项目后查看预测记录"
          description="预测记录按项目归属；跨项目的预测准确性与区间覆盖率统计待后端对应命令开放后再展示。"
        />
      ) : runsQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="预测记录加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : runsQuery.isError ? (
        <ErrorState
          code={runsQuery.error.code}
          message={describeError(runsQuery.error)}
          hint="预测记录加载失败，可重试。"
          retryable={isRetryableError(runsQuery.error)}
          onRetry={() => void runsQuery.refetch()}
        />
      ) : (
        <RunsTable
          runs={runs}
          loading={false}
          onSelect={(run: PredictionRunDto) => setSelectedRunId(run.id)}
          empty={
            <EmptyState title="该项目暂无预测记录" description="当前项目与筛选条件下还没有预测运行。" />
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
    </div>
  );
}

/**
 * 预测中心页面（docs/18 §2.2 `/predictions`、docs/03 §5.7）：
 * 模型目录与按项目的预测记录；预测结果、区间、误差与两次对比经抽屉完成。
 */
export function PredictionCenterPage() {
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
        <h1 className="text-2xl font-semibold text-foreground">预测中心</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          查看预测模型目录与各项目预测运行；预测为历史数据与模型假设下的估计，不代表确定结果，也不构成因果结论。
        </p>
      </header>

      <Tabs items={TAB_ITEMS} value={tab} onChange={switchTab} aria-label="预测中心页签" />

      <div className="flex-1 overflow-y-auto">
        {tab === "models" ? <ModelsPanel /> : <RunsPanel />}
      </div>
    </section>
  );
}
