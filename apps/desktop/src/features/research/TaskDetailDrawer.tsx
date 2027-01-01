import type { ReactNode } from "react";
import { type ResearchTaskDto } from "../../ipc/bindings";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Button, Drawer, ErrorState, Skeleton, TimeText } from "../../shared/ui";
import {
  EMPTY_REPORT_FILTERS,
  EMPTY_SOURCE_FILTERS,
  fallbackText,
  fetchReports,
  fetchSources,
  fetchTask,
  isTerminalTask,
  RESEARCH_KEYS,
} from "./research-data";
import { ReportStatusBadge, TaskStatusBadge } from "./ResearchBadges";

interface TaskDetailDrawerProps {
  taskId: string | null;
  onClose: () => void;
  onEdit: (task: ResearchTaskDto) => void;
  onViewSource: (sourceId: string) => void;
  onViewReport: (reportId: string) => void;
}

function DefinitionItem({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="text-sm text-foreground">{children}</dd>
    </div>
  );
}

/** 研究任务详情抽屉（docs/19 §5.1：任务信息 / 资料清单 / 研究报告）。 */
export function TaskDetailDrawer({ taskId, onClose, onEdit, onViewSource, onViewReport }: TaskDetailDrawerProps) {
  const taskQuery = useIpcQuery(
    taskId ? RESEARCH_KEYS.taskDetail(taskId) : ["research", "task-detail", "disabled"],
    () => fetchTask(taskId ?? ""),
    { enabled: Boolean(taskId) },
  );

  const sourcesQuery = useIpcQuery(
    taskId ? RESEARCH_KEYS.sources({ ...EMPTY_SOURCE_FILTERS, taskId }) : ["research", "sources", "disabled"],
    () => fetchSources({ ...EMPTY_SOURCE_FILTERS, taskId: taskId }, 1),
    { enabled: Boolean(taskId) },
  );

  const reportsQuery = useIpcQuery(
    taskId ? RESEARCH_KEYS.reports({ ...EMPTY_REPORT_FILTERS, taskId }) : ["research", "reports", "disabled"],
    () => fetchReports({ ...EMPTY_REPORT_FILTERS, taskId: taskId }, 1),
    { enabled: Boolean(taskId) },
  );

  if (!taskId) return null;

  const task: ResearchTaskDto | undefined = taskQuery.data;
  const terminal = task ? isTerminalTask(task.task_status) : false;
  const sources = sourcesQuery.data?.items ?? [];
  const reports = reportsQuery.data?.items ?? [];

  return (
    <Drawer
      open
      onClose={onClose}
      title={task?.title ?? "研究任务详情"}
      description={task ? `更新于 ${task.updated_at}` : undefined}
      width={480}
      footer={
        task ? (
          <Button type="button" variant="secondary" disabled={terminal} onClick={() => onEdit(task)}>
            编辑任务
          </Button>
        ) : null
      }
    >
      {taskQuery.isPending ? (
        <Skeleton lines={4} />
      ) : taskQuery.error ? (
        <ErrorState
          message={describeError(taskQuery.error)}
          code={taskQuery.error.code}
          retryable={isRetryableError(taskQuery.error)}
          onRetry={() => void taskQuery.refetch()}
          hint="研究任务加载失败，可重试或返回列表后重新打开。"
        />
      ) : task ? (
        <div className="flex flex-col gap-4">
          <dl className="grid grid-cols-2 gap-3">
            <DefinitionItem label="状态">
              <TaskStatusBadge status={task.task_status} />
            </DefinitionItem>
            <DefinitionItem label="更新时间">
              <TimeText date={task.updated_at} />
            </DefinitionItem>
            <DefinitionItem label="创建时间">
              <TimeText date={task.created_at} />
            </DefinitionItem>
          </dl>

          <DefinitionItem label="研究问题">
            <p className="whitespace-pre-wrap">{fallbackText(task.research_question)}</p>
          </DefinitionItem>
          <DefinitionItem label="研究目标">
            <p className="whitespace-pre-wrap">{fallbackText(task.objective)}</p>
          </DefinitionItem>
          <DefinitionItem label="研究范围">
            <p className="whitespace-pre-wrap">{fallbackText(task.scope)}</p>
          </DefinitionItem>

          <section className="flex flex-col gap-2">
            <h3 className="text-sm font-medium text-foreground">资料清单（{sources.length}）</h3>
            {sources.length === 0 ? (
              <p className="text-xs text-muted-foreground">暂无研究资料，可在资料库页签新增并关联本任务。</p>
            ) : (
              <ul className="flex flex-col gap-1.5">
                {sources.map((source) => (
                  <li key={source.id}>
                    <button
                      type="button"
                      className="w-full rounded-sm px-2 py-1.5 text-left text-sm text-primary hover:bg-surface-2"
                      onClick={() => onViewSource(source.id)}
                    >
                      {source.title}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="flex flex-col gap-2">
            <h3 className="text-sm font-medium text-foreground">研究报告（{reports.length}）</h3>
            {reports.length === 0 ? (
              <p className="text-xs text-muted-foreground">暂无研究报告，可在报告页签基于本任务生成。</p>
            ) : (
              <ul className="flex flex-col gap-1.5">
                {reports.map((report) => (
                  <li key={report.id}>
                    <button
                      type="button"
                      className="flex w-full items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left text-sm text-primary hover:bg-surface-2"
                      onClick={() => onViewReport(report.id)}
                    >
                      <span className="truncate">{report.title}</span>
                      <ReportStatusBadge status={report.report_status} />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      ) : null}
    </Drawer>
  );
}
