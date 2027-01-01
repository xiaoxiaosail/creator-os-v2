import { useState } from "react";
import { Link } from "react-router-dom";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  ErrorState,
  Pagination,
  Table,
  TimeText,
  type TableColumn,
} from "../../shared/ui";
import type { MigrationEntry } from "../../ipc/bindings";
import {
  SYSTEM_KEYS,
  SYSTEM_PAGE_SIZE,
  fetchDatabaseStatus,
  fetchMigrations,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

/** 数据库状态卡片（只读摘要，不展示文件路径，docs/16 §3.1）。 */
function StatCard({ label, value }: { label: string; value: string }) {
  return (
    <Card className="px-4 py-3">
      <p className="text-xs text-secondary">{label}</p>
      <p className="mt-1 text-base font-medium text-foreground">{value}</p>
    </Card>
  );
}

/** 数据库页（docs/18 §4.3：数据库状态、迁移版本、完整性检查摘要）。 */
export function DatabasePage() {
  const [page, setPage] = useState(1);
  const statusQuery = useIpcQuery(SYSTEM_KEYS.database, fetchDatabaseStatus);
  const migrationsQuery = useIpcQuery(SYSTEM_KEYS.migrations(page), () => fetchMigrations(page));

  const columns: TableColumn<MigrationEntry>[] = [
    { key: "version", title: "版本", render: (row) => `v${row.version}` },
    { key: "name", title: "名称", render: (row) => row.name },
    {
      key: "execution_status",
      title: "状态",
      render: (row) => (
        <Badge variant={row.execution_status === "failed" ? "danger" : "success"}>
          {row.execution_status}
        </Badge>
      ),
    },
    {
      key: "execution_duration_ms",
      title: "耗时",
      render: (row) => `${row.execution_duration_ms} ms`,
    },
    {
      key: "applied_at",
      title: "应用时间",
      render: (row) => <TimeText date={row.applied_at} absolute />,
    },
    { key: "app_version", title: "应用版本", render: (row) => row.app_version ?? "—" },
  ];

  const status = statusQuery.data;

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="数据库"
        description="数据库引擎、可达状态、Schema 版本与已应用迁移记录；备份与恢复在相邻页面维护。"
        action={
          <Link to="/settings/backups">
            <Button size="sm" variant="secondary">
              前往备份与恢复
            </Button>
          </Link>
        }
      />

      {statusQuery.error ? (
        <ErrorState
          message={describeError(statusQuery.error)}
          code={statusQuery.error.code}
          hint="数据库状态加载失败，可重试。"
          retryable={isRetryableError(statusQuery.error)}
          onRetry={() => void statusQuery.refetch()}
        />
      ) : (
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <StatCard label="数据库引擎" value={status?.engine ?? "—"} />
          <StatCard
            label="可达状态"
            value={status ? (status.reachable ? "可达" : "不可达") : "—"}
          />
          <StatCard label="Schema 版本" value={status ? `v${status.schema_version}` : "—"} />
          <StatCard label="失败迁移" value={status ? String(status.failed_migrations) : "—"} />
        </div>
      )}

      <Card
        header={<span className="text-sm font-medium text-foreground">迁移记录</span>}
      >
        <div className="flex flex-col gap-3">
          <Table
            columns={columns}
            data={migrationsQuery.data?.items ?? []}
            rowKey={(row) => `${row.version}-${row.name}`}
            loading={migrationsQuery.isPending}
            empty={
              <EmptyState
                title="暂无迁移记录"
                description="尚未记录已应用的数据库迁移。"
              />
            }
          />
          {(migrationsQuery.data?.total ?? 0) > SYSTEM_PAGE_SIZE ? (
            <Pagination
              page={page}
              pageSize={SYSTEM_PAGE_SIZE}
              total={migrationsQuery.data?.total ?? 0}
              onPageChange={setPage}
            />
          ) : null}
        </div>
      </Card>
    </div>
  );
}
