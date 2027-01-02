import type { ReactNode } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Drawer, EmptyState, ErrorState, TimeText } from "../../shared/ui";
import { AiTaskStatusBadge, ConnectionBadge } from "./ai-badges";
import {
  AI_KEYS,
  canReviewTask,
  fallbackText,
  fetchTask,
} from "./ai-data";
import { AiArtifactReviewPanel } from "./AiArtifactReviewPanel";

interface TaskDetailDrawerProps {
  taskId: string;
  onClose: () => void;
}

function DetailField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="text-sm text-foreground">{children}</span>
    </div>
  );
}

/**
 * AI 任务详情抽屉（docs/19 §7.1 右列详情、docs/05 §8.4）：只读展示任务元数据与输入摘要；
 * `pending_review` 状态下挂载产出物审核面板（W5-12）；重试 / 取消等操作入口归属后续生命周期命令卡。
 */
export function TaskDetailDrawer({ taskId, onClose }: TaskDetailDrawerProps) {
  const query = useIpcQuery(AI_KEYS.taskDetail(taskId), () => fetchTask(taskId), {
    refetchOnWindowFocus: false,
  });

  return (
    <Drawer open onClose={onClose} title="AI 任务详情" width={420}>
      {query.status === "pending" ? (
        <EmptyState title="加载中…" />
      ) : query.isError ? (
        <ErrorState
          message={describeError(query.error)}
          hint="任务详情加载失败，可重试。"
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
        />
      ) : (
        (() => {
          const task = query.data;
          return (
            <div className="flex flex-col gap-4">
              <div className="flex items-center justify-between gap-3">
                <span className="text-base font-medium text-foreground">
                  {fallbackText(task.task_name)}
                </span>
                <AiTaskStatusBadge status={task.task_status} />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <DetailField label="任务类型">{fallbackText(task.task_type)}</DetailField>
                <DetailField label="接入通道">
                  <ConnectionBadge connectionType={task.connection_type} />
                </DetailField>
                <DetailField label="服务商 / 模型">
                  {fallbackText(task.provider_id)}
                  {task.model_id ? ` · ${fallbackText(task.model_id)}` : null}
                </DetailField>
                <DetailField label="客户端 ID">{fallbackText(task.client_id)}</DetailField>
                <DetailField label="来源模块">{fallbackText(task.source_module)}</DetailField>
                <DetailField label="来源对象">
                  {fallbackText(task.source_object_type)}
                  {task.source_object_id ? ` · ${task.source_object_id}` : null}
                </DetailField>
                <DetailField label="关联项目 ID">{fallbackText(task.related_project_id)}</DetailField>
                <DetailField label="优先级">
                  {task.priority ?? "—"}
                </DetailField>
              </div>

              <DetailField label="输入摘要">
                <span className="whitespace-pre-wrap">{fallbackText(task.input_summary)}</span>
              </DetailField>
              <DetailField label="输入引用">{fallbackText(task.input_reference)}</DetailField>
              <DetailField label="发起者">{fallbackText(task.created_by)}</DetailField>

              <div className="grid grid-cols-2 gap-3">
                <DetailField label="开始时间">
                  <TimeText date={task.started_at} absolute />
                </DetailField>
                <DetailField label="完成时间">
                  <TimeText date={task.completed_at} absolute />
                </DetailField>
                <DetailField label="创建时间">
                  <TimeText date={task.created_at} absolute />
                </DetailField>
                <DetailField label="更新时间">
                  <TimeText date={task.updated_at} absolute />
                </DetailField>
              </div>

              {canReviewTask(task.task_status) ? (
                <AiArtifactReviewPanel task={task} onReviewed={() => void query.refetch()} />
              ) : null}
            </div>
          );
        })()
      )}
    </Drawer>
  );
}
