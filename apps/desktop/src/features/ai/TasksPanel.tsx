import { useMemo, useState } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Button,
  Card,
  EmptyState,
  ErrorState,
  Pagination,
  Select,
  Table,
  TimeText,
} from "../../shared/ui";
import { AiTaskStatusBadge, ConnectionBadge } from "./ai-badges";
import {
  AI_KEYS,
  AI_PAGE_SIZE,
  CONNECTION_OPTIONS,
  EMPTY_TASK_FILTERS,
  TASK_STATUS_OPTIONS,
  fallbackText,
  fetchTasks,
  type AiTaskDto,
  type AiTaskFilters,
} from "./ai-data";
import { AiTaskCreateDialog } from "./AiTaskCreateDialog";
import { TaskDetailDrawer } from "./TaskDetailDrawer";

/**
 * 任务与调用记录页签（docs/18 §4.2、docs/19 §7.1 左列任务列表、docs/05 §8.4）：
 * 分页 + 状态 / 通道筛选，行内只读查看任务详情；顶部入口打开 AI 任务创建对话框（W5-12）；
 * 重试 / 取消命令未在生成物中暴露，本页签不渲染对应操作按钮。
 */
export function TasksPanel() {
  const [filters, setFilters] = useState<AiTaskFilters>(EMPTY_TASK_FILTERS);
  const [page, setPage] = useState(1);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [createOpen, setCreateOpen] = useState(false);

  const query = useIpcQuery(AI_KEYS.tasks(filters), () => fetchTasks(filters, page), {
    refetchOnWindowFocus: false,
  });

  const channelFiltered = useMemo(() => {
    const rows = query.data?.items ?? [];
    if (!filters.channel) return rows;
    return rows.filter((task) => task.connection_type === filters.channel);
  }, [query.data, filters.channel]);

  const statusFilter = (status: string | null) => {
    setFilters((prev) => ({ ...prev, status }));
    setPage(1);
  };

  const channelFilter = (channel: string | null) => {
    setFilters((prev) => ({ ...prev, channel }));
    setPage(1);
  };

  if (query.status === "pending") {
    return <Card><EmptyState title="加载中…" /></Card>;
  }

  if (query.isError) {
    return (
      <ErrorState
        message={describeError(query.error)}
        hint="任务列表加载失败，可重试。"
        retryable={isRetryableError(query.error)}
        onRetry={() => void query.refetch()}
      />
    );
  }

  const columns = [
    {
      key: "title",
      title: "任务",
      render: (task: AiTaskDto) => (
        <div className="flex flex-col gap-0.5">
          <span className="text-sm font-medium text-foreground">{fallbackText(task.task_name)}</span>
          <span className="text-xs text-muted-foreground">{fallbackText(task.task_type)}</span>
        </div>
      ),
    },
    {
      key: "status",
      title: "状态",
      render: (task: AiTaskDto) => <AiTaskStatusBadge status={task.task_status} />,
    },
    {
      key: "connection",
      title: "通道",
      render: (task: AiTaskDto) => <ConnectionBadge connectionType={task.connection_type} />,
    },
    {
      key: "provider-model",
      title: "服务商 / 模型",
      render: (task: AiTaskDto) => (
        <span className="text-sm text-secondary">
          {fallbackText(task.provider_id)}
          {task.model_id ? ` · ${fallbackText(task.model_id)}` : null}
        </span>
      ),
    },
    {
      key: "related",
      title: "关联对象",
      render: (task: AiTaskDto) => (
        <span className="text-sm text-secondary">
          {fallbackText(task.source_object_type)}
          {task.source_object_id ? ` · ${task.source_object_id}` : null}
        </span>
      ),
    },
    {
      key: "created-at",
      title: "创建时间",
      render: (task: AiTaskDto) => <TimeText date={task.created_at} absolute />,
    },
  ];

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-3">
        <Select
          aria-label="按任务状态筛选"
          className="w-44"
          clearable
          options={[
            { value: "", label: "全部状态" },
            ...TASK_STATUS_OPTIONS.map((option) => ({ value: option.value, label: option.label })),
          ]}
          value={filters.status ?? ""}
          onChange={(value) => statusFilter(value || null)}
          placeholder="全部状态"
        />
        <Select
          aria-label="按接入通道筛选"
          className="w-56"
          clearable
          options={[{ value: "", label: "全部通道" }, ...CONNECTION_OPTIONS]}
          value={filters.channel ?? ""}
          onChange={(value) => channelFilter(value || null)}
          placeholder="全部通道"
        />
        <Button variant="primary" className="ml-auto" onClick={() => setCreateOpen(true)}>
          新建 AI 任务
        </Button>
      </div>

      <Table<AiTaskDto>
        columns={columns}
        data={channelFiltered}
        rowKey={(task) => task.id}
        onRowClick={(task) => setSelectedId(task.id)}
        empty={
          <EmptyState
            title="暂无 AI 任务"
            description="提交 AI 任务后，任务与调用记录将在此按创建时间倒序展示。"
          />
        }
      />

      <Pagination
        page={page}
        pageSize={AI_PAGE_SIZE}
        total={query.data?.total ?? 0}
        onPageChange={setPage}
      />

      <AiTaskCreateDialog open={createOpen} onClose={() => setCreateOpen(false)} />

      {selectedId ? (
        <TaskDetailDrawer taskId={selectedId} onClose={() => setSelectedId(null)} />
      ) : null}
    </div>
  );
}
