import { useQueryClient } from "@tanstack/react-query";
import { HardDrive } from "lucide-react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Badge,
  Banner,
  Button,
  EmptyState,
  ErrorState,
  Table,
  TimeText,
  type TableColumn,
} from "../../shared/ui";
import { useToast } from "../../shared/ui";
import type { StorageRootDto } from "../../ipc/bindings";
import {
  SYSTEM_KEYS,
  fetchStorageRoots,
  storageStatusMeta,
  storageTypeLabel,
  testStorageRoot,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

/** 存储与 NAS 页（docs/03 §5.13、docs/18 §4.3、docs/16 §5）：存储根列表、状态与连接测试。 */
export function StoragePage() {
  const queryClient = useQueryClient();
  const toast = useToast();
  const rootsQuery = useIpcQuery(SYSTEM_KEYS.storageRoots, fetchStorageRoots);

  const testMutation = useIpcMutation((id: string) => testStorageRoot(id), {
    invalidate: { queryClient, prefixes: [SYSTEM_KEYS.storageRoots] },
    onSuccess: () => toast.success("连接测试完成"),
  });

  const roots = rootsQuery.data?.items ?? [];
  const offlineCount = roots.filter((root) => root.status === "offline").length;

  const columns: TableColumn<StorageRootDto>[] = [
    {
      key: "name",
      title: "名称",
      render: (root) => (
        <span className="inline-flex items-center gap-2">
          <span className="text-foreground">{root.storage_name}</span>
          {root.is_default ? <Badge variant="neutral">默认</Badge> : null}
        </span>
      ),
    },
    { key: "type", title: "类型", render: (root) => storageTypeLabel(root.storage_type) },
    {
      key: "status",
      title: "状态",
      render: (root) => {
        const meta = storageStatusMeta(root.status);
        return <Badge variant={meta.badge === "storage_online" ? "success" : "danger"}>{meta.label}</Badge>;
      },
    },
    {
      key: "last_checked_at",
      title: "上次检查",
      render: (root) => <TimeText date={root.last_checked_at} absolute />,
    },
    {
      key: "last_error",
      title: "最近错误",
      render: (root) => root.last_error ?? "—",
    },
  ];

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="存储与 NAS"
        description="本地与 NAS 存储根的连接状态；离线根不阻塞当前本地工作，恢复在线后可重新测试。"
      />

      {offlineCount > 0 ? (
        <Banner
          type="warning"
          title="存在离线存储根"
          description="离线期间素材记录保留，优先使用本地工作副本；恢复在线后重新执行连接测试。"
        />
      ) : null}

      {rootsQuery.isPending ? (
        <Table columns={columns} data={[]} rowKey={(root) => root.id} loading />
      ) : rootsQuery.error ? (
        <ErrorState
          message={describeError(rootsQuery.error)}
          code={rootsQuery.error.code}
          hint="存储根列表加载失败，可重试。"
          retryable={isRetryableError(rootsQuery.error)}
          onRetry={() => void rootsQuery.refetch()}
        />
      ) : (
        <Table
          columns={columns}
          data={roots}
          rowKey={(root) => root.id}
          empty={
            <EmptyState
              icon={<HardDrive className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
              title="暂无存储根"
              description="当前尚未配置本地或 NAS 存储根；存储根的新增与编辑由后续资产配置流程接入。"
            />
          }
          rowActions={(root) => (
            <Button
              size="sm"
              variant="secondary"
              loading={testMutation.isPending && testMutation.variables === root.id}
              onClick={() =>
                testMutation.mutate(root.id, {
                  onError: (error) =>
                    toast.error(describeError(error), { description: error.trace_id ?? undefined }),
                })
              }
            >
              连接测试
            </Button>
          )}
        />
      )}
    </div>
  );
}
