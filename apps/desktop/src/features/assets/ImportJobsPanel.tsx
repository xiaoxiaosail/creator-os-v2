/**
 * 导入任务面板（W5-03、docs/19 §4.2 导入进度、docs/05 §9.1 导入链路、docs/04 §5.4 file_import_jobs）。
 *
 * 进度与状态全部来自后端任务记录（不伪造百分比）；失败可重试、进行中可取消；
 * 变更成功后失效素材与导入任务缓存，由事件 / 刷新联动列表。
 */

import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import { Button, EmptyState, Progress, Select, TimeText } from "../../shared/ui";
import { commands, type ImportJobDto } from "../../ipc/bindings";
import {
  ASSET_INVALIDATION_PREFIXES,
  ASSET_KEYS,
  fallbackText,
  fetchImportJobs,
  isCancellableImport,
  isRetryableImport,
} from "./asset-data";
import { ImportStatusBadge } from "./AssetBadges";

/** 进行中态（等待 / 复制 / 校验）进度条展示不确定动画，不用假百分比。 */
function indeterminateProgress(job: ImportJobDto): number | null {
  if (job.status === "pending" || job.status === "verifying") return null;
  return job.progress;
}

export function ImportJobsPanel() {
  const queryClient = useQueryClient();
  const [statusFilter, setStatusFilter] = useState<string | null>(null);

  const jobsQuery = useIpcQuery(ASSET_KEYS.importJobs(statusFilter, 1), () => fetchImportJobs(statusFilter, 1));

  const retryMutation = useIpcMutation((id: string) => commands.assetImportRetry({ id }), {
    invalidate: { queryClient, prefixes: ASSET_INVALIDATION_PREFIXES },
  });

  const cancelMutation = useIpcMutation((id: string) => commands.assetImportCancel({ id }), {
    invalidate: { queryClient, prefixes: ASSET_INVALIDATION_PREFIXES },
  });

  const jobs = jobsQuery.data?.items ?? [];

  return (
    <div className="flex flex-col gap-3">
      <Select
        options={[
          { value: "", label: "全部状态" },
          { value: "pending", label: "等待中" },
          { value: "copying", label: "复制中" },
          { value: "verifying", label: "校验中" },
          { value: "completed", label: "已完成" },
          { value: "failed", label: "失败" },
          { value: "cancelled", label: "已取消" },
        ]}
        value={statusFilter}
        onChange={(next) => setStatusFilter(next || null)}
        placeholder="全部状态"
        aria-label="按导入状态筛选"
        className="w-36"
      />

      {jobsQuery.isPending ? (
        <p className="text-sm text-muted-foreground">加载导入任务…</p>
      ) : jobs.length === 0 ? (
        <EmptyState title="暂无导入任务" description="从本地选择文件或目录导入素材后，任务进度将在此展示。" />
      ) : (
        <ul className="flex flex-col gap-2">
          {jobs.map((job) => (
            <li key={job.id} className="rounded-md border border-border p-3">
              <div className="flex items-center justify-between gap-2">
                <span className="truncate text-sm font-medium text-foreground">{fallbackText(job.original_file_name)}</span>
                <ImportStatusBadge code={job.status} />
              </div>
              <div className="mt-2">
                <Progress value={indeterminateProgress(job)} label={`进度 ${job.progress}%`} />
              </div>
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
                <span>来源：{fallbackText(job.source_path)}</span>
                <span>尝试次数：{job.attempt_count}</span>
                <span>
                  创建：<TimeText date={job.created_at} />
                </span>
              </div>
              {job.error_message ? (
                <p className="mt-1 break-all text-xs text-danger">{fallbackText(job.error_message)}</p>
              ) : null}
              {(() => {
                const actionError =
                  retryMutation.variables === job.id
                    ? retryMutation.error
                    : cancelMutation.variables === job.id
                      ? cancelMutation.error
                      : null;
                return actionError ? (
                  <p className="mt-1 text-xs text-danger">{describeError(actionError)}</p>
                ) : null;
              })()}
              <div className="mt-2 flex flex-wrap gap-2">
                {isRetryableImport(job.status) ? (
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    loading={retryMutation.isPending && retryMutation.variables === job.id}
                    onClick={() => retryMutation.mutate(job.id)}
                  >
                    重试导入
                  </Button>
                ) : null}
                {isCancellableImport(job.status) ? (
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    loading={cancelMutation.isPending && cancelMutation.variables === job.id}
                    onClick={() => cancelMutation.mutate(job.id)}
                  >
                    取消任务
                  </Button>
                ) : null}
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
