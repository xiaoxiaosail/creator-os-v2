import { useState } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Badge,
  Card,
  EmptyState,
  ErrorState,
  Pagination,
  Table,
  TimeText,
  type TableColumn,
} from "../../shared/ui";
import type { AuditLogEntry } from "../../ipc/bindings";
import {
  SYSTEM_KEYS,
  SYSTEM_PAGE_SIZE,
  fetchAudit,
  operationStatusMeta,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

/** 操作审计页（docs/18 §4.3、docs/16 §9.1）：谁、何时、对什么、做了什么、结果如何。 */
export function AuditPage() {
  const [page, setPage] = useState(1);
  const auditQuery = useIpcQuery(SYSTEM_KEYS.audit(null, null, page), () => fetchAudit(page, null, null));

  const columns: TableColumn<AuditLogEntry>[] = [
    {
      key: "created_at",
      title: "时间",
      render: (row) => <TimeText date={row.created_at} absolute />,
    },
    {
      key: "action",
      title: "操作",
      render: (row) => (
        <span>
          <span className="text-secondary">{row.actor_type}</span>
          <span className="mx-1">·</span>
          <span className="text-foreground">{row.action_type}</span>
        </span>
      ),
    },
    {
      key: "resource",
      title: "对象",
      render: (row) => (
        <span>
          <span className="text-secondary">{row.resource_type}</span>
          {row.resource_id ? <span className="text-muted-foreground"> / {row.resource_id}</span> : null}
        </span>
      ),
    },
    {
      key: "operation_status",
      title: "结果",
      render: (row) => {
        const meta = operationStatusMeta(row.operation_status);
        return <Badge variant={meta.tone}>{meta.label}</Badge>;
      },
    },
    {
      key: "actor_source",
      title: "来源",
      render: (row) => row.actor_source ?? "—",
    },
    {
      key: "trace_id",
      title: "跟踪 ID",
      render: (row) => row.trace_id ?? "—",
    },
  ];

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="操作审计"
        description="关键操作的不可变审计记录；快照内容已脱敏，不展示凭据或内部路径。"
      />

      {auditQuery.error ? (
        <ErrorState
          message={describeError(auditQuery.error)}
          code={auditQuery.error.code}
          hint="审计记录加载失败，可重试。"
          retryable={isRetryableError(auditQuery.error)}
          onRetry={() => void auditQuery.refetch()}
        />
      ) : (
        <Card>
          <Table
            columns={columns}
            data={auditQuery.data?.items ?? []}
            rowKey={(row) => row.id}
            loading={auditQuery.isPending}
            empty={
              <EmptyState
                title="暂无审计记录"
                description="关键操作写入后会出现在这里。"
              />
            }
          />
          {(auditQuery.data?.total ?? 0) > SYSTEM_PAGE_SIZE ? (
            <Pagination
              page={page}
              pageSize={SYSTEM_PAGE_SIZE}
              total={auditQuery.data?.total ?? 0}
              onPageChange={setPage}
            />
          ) : null}
        </Card>
      )}
    </div>
  );
}
