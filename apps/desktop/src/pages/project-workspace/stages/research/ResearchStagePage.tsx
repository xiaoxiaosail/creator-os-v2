/**
 * 项目工作台 · 研究阶段（W5-06、docs/03 §4.4、docs/05 §7.2/§7.3、docs/18 §3.1、docs/19 §5.1）：
 * 按项目列出研究任务，进入任务查看资料（来源）与报告入口；缺失 / 空状态如实展示，不伪造条目。
 * 研究主张与主张-证据关联、报告历史版本切换 / 恢复命令缺口沿 W5-04 申报，本页不展示相关操作。
 */
import { useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { describeError, isRetryableError } from "../../../../shared/api";
import { useIpcQuery } from "../../../../shared/hooks";
import { Button, EmptyState, ErrorState, Skeleton, TimeText } from "../../../../shared/ui";
import {
  RESEARCH_KEYS,
  EMPTY_TASK_FILTERS,
  EMPTY_SOURCE_FILTERS,
  EMPTY_REPORT_FILTERS,
  fetchTasks,
  fetchSources,
  fetchReports,
  type ResearchTaskDto,
} from "../../../../features/research/research-data";
import { ReportStatusBadge, TagBadge, TaskStatusBadge } from "../../../../features/research/ResearchBadges";

export function ResearchStagePage() {
  const { projectId } = useParams<{ projectId: string }>();
  const navigate = useNavigate();

  const taskFilters = { ...EMPTY_TASK_FILTERS, projectId: projectId ?? null };
  const tasksQuery = useIpcQuery(RESEARCH_KEYS.tasks(taskFilters), () => fetchTasks(taskFilters, 1));
  const tasks = tasksQuery.data?.items ?? [];

  const [activeTaskId, setActiveTaskId] = useState<string | null>(null);
  const selectedTaskId = activeTaskId ?? tasks[0]?.id ?? null;

  const sourceFilters = { ...EMPTY_SOURCE_FILTERS, taskId: selectedTaskId };
  const reportFilters = { ...EMPTY_REPORT_FILTERS, taskId: selectedTaskId };
  const sourcesQuery = useIpcQuery(RESEARCH_KEYS.sources(sourceFilters), () => fetchSources(sourceFilters, 1), {
    enabled: selectedTaskId != null,
  });
  const reportsQuery = useIpcQuery(RESEARCH_KEYS.reports(reportFilters), () => fetchReports(reportFilters, 1), {
    enabled: selectedTaskId != null,
  });

  const sources = sourcesQuery.data?.items ?? [];
  const reports = reportsQuery.data?.items ?? [];

  const selectTask = (task: ResearchTaskDto) => {
    setActiveTaskId(task.id);
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-xl font-semibold text-foreground">项目研究</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          围绕当前项目建立研究问题、目标与范围；查看资料来源与研究报告。
        </p>
      </header>

      <div className="flex flex-wrap items-center justify-end gap-2">
        <Button type="button" variant="secondary" onClick={() => navigate("/research")}>
          研究中心
        </Button>
      </div>

      {tasksQuery.error ? (
        <ErrorState
          message={describeError(tasksQuery.error)}
          code={tasksQuery.error.code}
          retryable={isRetryableError(tasksQuery.error)}
          onRetry={() => void tasksQuery.refetch()}
          hint="研究任务加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : tasksQuery.isPending ? (
        <Skeleton lines={3} className="max-w-md" />
      ) : tasks.length === 0 ? (
        <EmptyState
          title="暂无研究任务"
          description="当前项目还没有研究任务；可在研究中心新建任务并关联本项目。"
          action={
            <Button type="button" size="sm" onClick={() => navigate("/research")}>
              前往研究中心
            </Button>
          }
        />
      ) : (
        <div className="flex flex-1 flex-col gap-4 overflow-y-auto">
          <ul className="flex flex-col gap-2">
            {tasks.map((task) => {
              const active = task.id === selectedTaskId;
              return (
                <li key={task.id}>
                  <button
                    type="button"
                    aria-pressed={active}
                    onClick={() => selectTask(task)}
                    className={`flex w-full flex-wrap items-center gap-3 rounded-md border p-3 text-left ${
                      active ? "border-primary/50 bg-primary-soft/30" : "border-border"
                    }`}
                  >
                    <span className="min-w-0 flex-1">
                      <span className="block truncate font-medium text-foreground">{task.title}</span>
                      <span className="block text-xs text-muted-foreground">
                        {task.research_question ?? "—"}
                      </span>
                    </span>
                    <TaskStatusBadge status={task.task_status} />
                    <TimeText date={task.updated_at} />
                  </button>
                </li>
              );
            })}
          </ul>

          <div className="grid gap-4 lg:grid-cols-2">
            <div className="flex flex-col gap-2 rounded-md border border-border p-3">
              <h2 className="text-sm font-medium text-foreground">研究资料</h2>
              {sourcesQuery.isPending ? (
                <p className="text-sm text-muted-foreground">加载资料…</p>
              ) : sources.length === 0 ? (
                <p className="text-sm text-muted-foreground">该任务暂未收录资料来源。</p>
              ) : (
                <ul className="flex flex-col gap-2">
                  {sources.map((source) => (
                    <li key={source.id} className="flex flex-wrap items-center gap-2">
                      <span className="min-w-0 flex-1 truncate text-sm text-foreground">
                        {source.title}
                      </span>
                      <TagBadge label={source.source_type} />
                      <span className="text-xs text-muted-foreground">
                        {source.author ?? source.publisher ?? "—"}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </div>

            <div className="flex flex-col gap-2 rounded-md border border-border p-3">
              <h2 className="text-sm font-medium text-foreground">研究报告</h2>
              {reportsQuery.isPending ? (
                <p className="text-sm text-muted-foreground">加载报告…</p>
              ) : reports.length === 0 ? (
                <p className="text-sm text-muted-foreground">该任务暂未生成报告。</p>
              ) : (
                <ul className="flex flex-col gap-2">
                  {reports.map((report) => (
                    <li key={report.id} className="flex flex-wrap items-center gap-2">
                      <span className="min-w-0 flex-1 truncate text-sm text-foreground">{report.title}</span>
                      {report.version_number != null ? (
                        <span className="text-xs text-muted-foreground">v{report.version_number}</span>
                      ) : null}
                      <ReportStatusBadge status={report.report_status} />
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
