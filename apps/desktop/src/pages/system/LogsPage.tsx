import { useEffect, useState } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Badge,
  Card,
  EmptyState,
  ErrorState,
  Pagination,
  Select,
  Table,
  TimeText,
  type SelectOption,
  type TableColumn,
} from "../../shared/ui";
import type { SystemLogEntry } from "../../ipc/bindings";
import {
  LOG_LEVEL_OPTIONS,
  SYSTEM_KEYS,
  SYSTEM_PAGE_SIZE,
  fetchLogs,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

const LEVEL_OPTIONS: SelectOption[] = [
  { value: "", label: "全部级别" },
  ...LOG_LEVEL_OPTIONS,
];

/** 系统日志页（docs/18 §4.3、docs/16 §9.2）：级别筛选与分页查阅。 */
export function LogsPage() {
  const [level, setLevel] = useState<string | null>(null);
  const [page, setPage] = useState(1);

  useEffect(() => {
    setPage(1);
  }, [level]);

  const logsQuery = useIpcQuery(SYSTEM_KEYS.logs(level, page), () => fetchLogs(page, level));

  const columns: TableColumn<SystemLogEntry>[] = [
    {
      key: "created_at",
      title: "时间",
      render: (row) => <TimeText date={row.created_at} absolute />,
    },
    {
      key: "log_level",
      title: "级别",
      render: (row) => <Badge variant="neutral">{row.log_level}</Badge>,
    },
    { key: "module_name", title: "模块", render: (row) => row.module_name },
    { key: "event_code", title: "事件码", render: (row) => row.event_code },
    { key: "message", title: "消息", render: (row) => row.message },
  ];

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="系统日志"
        description="应用运行日志；详细调试日志需显式开启并设保留期（docs/16 §9.2）。"
        action={
          <Select
            aria-label="日志级别"
            className="w-36"
            options={LEVEL_OPTIONS}
            value={level ?? ""}
            onChange={(value) => setLevel(value === "" ? null : value)}
          />
        }
      />

      {logsQuery.error ? (
        <ErrorState
          message={describeError(logsQuery.error)}
          code={logsQuery.error.code}
          hint="系统日志加载失败，可重试。"
          retryable={isRetryableError(logsQuery.error)}
          onRetry={() => void logsQuery.refetch()}
        />
      ) : (
        <Card>
          <Table
            columns={columns}
            data={logsQuery.data?.items ?? []}
            rowKey={(row) => row.id}
            loading={logsQuery.isPending}
            empty={
              <EmptyState
                title="暂无系统日志"
                description="当前筛选条件下没有日志记录。"
              />
            }
          />
          {(logsQuery.data?.total ?? 0) > SYSTEM_PAGE_SIZE ? (
            <Pagination
              page={page}
              pageSize={SYSTEM_PAGE_SIZE}
              total={logsQuery.data?.total ?? 0}
              onPageChange={setPage}
            />
          ) : null}
        </Card>
      )}
    </div>
  );
}
