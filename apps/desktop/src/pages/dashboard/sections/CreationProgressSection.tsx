import { Link } from "react-router-dom";
import { ListChecks } from "lucide-react";
import { describeError, isRetryableError } from "../../../shared/api";
import { useIpcQuery } from "../../../shared/hooks";
import { EmptyState, ErrorState, MetricValue, Skeleton } from "../../../shared/ui";
import {
  DASHBOARD_KEYS,
  PROGRESS_BUCKETS,
  fetchProjects,
  projectStatusLabel,
  PROJECT_STATUS_META,
  type ProjectDto,
} from "../dashboard-data";
import { SectionShell } from "./SectionShell";

/**
 * C. 创作进度（docs/03 §3.2 C）：按工作流状态统计项目数量。
 * 这些数字是工作流状态统计，不是内容质量评价；无项目时给引导，不展示假的 0 指标面板。
 */
export function CreationProgressSection() {
  const { data, isPending, isError, error, refetch } = useIpcQuery(
    DASHBOARD_KEYS.projects,
    fetchProjects,
  );

  return (
    <SectionShell title="创作进度" description="按工作流阶段统计的项目分布">
      {isPending ? (
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-4" aria-label="创作进度加载中">
          {Array.from({ length: 8 }).map((_, index) => (
            <Skeleton key={index} lines={1} />
          ))}
        </div>
      ) : isError ? (
        <ErrorState
          message={error ? describeError(error) : "进度统计加载失败"}
          hint="进度统计加载失败，其他分区不受影响。"
          retryable={error ? isRetryableError(error) : false}
          onRetry={() => void refetch()}
        />
      ) : !data || data.items.length === 0 ? (
        <EmptyState
          icon={<ListChecks className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
          title="暂无创作进度"
          description="项目进入选题、文案、分镜、拍摄、剪辑、发布等阶段后，这里会展示各阶段数量。"
          action={
            <Link to="/projects/new" className="text-sm text-primary hover:underline">
              新建内容项目
            </Link>
          }
        />
      ) : (
        <ProgressGrid items={data.items} />
      )}
    </SectionShell>
  );
}

function ProgressGrid({ items }: { items: ProjectDto[] }) {
  const counts = new Map<string, number>();
  for (const project of items) {
    counts.set(project.project_status, (counts.get(project.project_status) ?? 0) + 1);
  }

  const buckets = PROGRESS_BUCKETS.map((status) => ({
    status,
    label: projectStatusLabel(status),
    count: counts.get(status) ?? 0,
  }));
  const otherCount = items.reduce((sum, project) => {
    const meta = PROJECT_STATUS_META[project.project_status];
    return meta?.group === "other" ? sum + 1 : sum;
  }, 0);

  return (
    <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
      {buckets.map((bucket) => (
        <div key={bucket.status} className="flex flex-col gap-1 rounded-lg border border-border px-3 py-2">
          <span className="text-xs text-muted-foreground">{bucket.label}</span>
          <MetricValue value={bucket.count} />
        </div>
      ))}
      {otherCount > 0 ? (
        <div className="flex flex-col gap-1 rounded-lg border border-border px-3 py-2">
          <span className="text-xs text-muted-foreground">其他状态</span>
          <MetricValue value={otherCount} />
        </div>
      ) : null}
    </div>
  );
}
