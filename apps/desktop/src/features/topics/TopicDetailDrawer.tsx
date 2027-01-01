import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { commands, type ArchiveTopicPayload, type TopicDto } from "../../ipc/bindings";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Banner,
  Button,
  Dialog,
  Drawer,
  ErrorState,
  Skeleton,
  TimeText,
} from "../../shared/ui";
import {
  fallbackText,
  fetchTopic,
  INVALIDATION_PREFIXES,
  isTerminalTopic,
  TOPIC_KEYS,
} from "./topic-data";
import { PriorityBadge, TagBadge, TopicStatusBadge } from "./TopicBadges";

interface TopicDetailDrawerProps {
  topicId: string | null;
  onClose: () => void;
  onEdit: (topic: TopicDto) => void;
  onConvert: (topic: TopicDto) => void;
}

function DefinitionItem({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="text-sm text-foreground">{children}</dd>
    </div>
  );
}

/** 选题详情抽屉（docs/19 §4.1、docs/02 CREA-002）：字段只读展示，编辑 / 转项目 / 归档在抽屉内发起。 */
export function TopicDetailDrawer({ topicId, onClose, onEdit, onConvert }: TopicDetailDrawerProps) {
  const queryClient = useQueryClient();
  const [confirmArchive, setConfirmArchive] = useState(false);

  const query = useIpcQuery(
    topicId ? TOPIC_KEYS.topicDetail(topicId) : ["topics", "detail", "disabled"],
    () => fetchTopic(topicId ?? ""),
    { enabled: Boolean(topicId) },
  );

  const archiveMutation = useIpcMutation(
    (payload: ArchiveTopicPayload) => commands.topicArchive(payload),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  if (!topicId) return null;

  const topic: TopicDto | undefined = query.data;
  const terminal = topic ? isTerminalTopic(topic.topic_status) : false;

  const onArchive = () => {
    if (!topic) return;
    archiveMutation.mutate({ id: topic.id, expected_revision: topic.revision });
  };

  return (
    <Drawer
      open
      onClose={onClose}
      title={topic?.title ?? "选题详情"}
      description={topic ? `更新于 ${topic.updated_at}` : undefined}
      width={480}
      footer={
        topic ? (
          <>
            <Button
              type="button"
              variant="danger"
              disabled={terminal || archiveMutation.isPending}
              onClick={() => setConfirmArchive(true)}
            >
              归档选题
            </Button>
            <Button type="button" variant="secondary" disabled={terminal} onClick={() => onEdit(topic)}>
              编辑
            </Button>
            <Button type="button" onClick={() => onConvert(topic)}>
              转为项目
            </Button>
          </>
        ) : null
      }
    >
      {query.isPending ? (
        <div className="flex flex-col gap-3">
          <Skeleton lines={3} />
        </div>
      ) : query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="选题详情加载失败，可重试或返回列表后重新打开。"
        />
      ) : topic ? (
        <div className="flex flex-col gap-4">
          {archiveMutation.error ? (
            <Banner type="danger" title="归档失败" description={describeError(archiveMutation.error)} />
          ) : null}

          <dl className="grid grid-cols-2 gap-3">
            <DefinitionItem label="状态">
              <TopicStatusBadge status={topic.topic_status} />
            </DefinitionItem>
            <DefinitionItem label="优先级">
              <PriorityBadge priority={topic.priority} />
            </DefinitionItem>
            <DefinitionItem label="内容类型">
              <TagBadge label={topic.content_type} />
            </DefinitionItem>
            <DefinitionItem label="更新时间">
              <TimeText date={topic.updated_at} />
            </DefinitionItem>
            <DefinitionItem label="目标受众">{fallbackText(topic.target_audience)}</DefinitionItem>
            <DefinitionItem label="受众需求">{fallbackText(topic.audience_need)}</DefinitionItem>
          </dl>

          <DefinitionItem label="核心观点">
            <p className="whitespace-pre-wrap">{fallbackText(topic.core_angle)}</p>
          </DefinitionItem>
          <DefinitionItem label="内容价值">
            <p className="whitespace-pre-wrap">{fallbackText(topic.content_value)}</p>
          </DefinitionItem>
          <DefinitionItem label="差异化">{fallbackText(topic.differentiation)}</DefinitionItem>
          <DefinitionItem label="营销目标">{fallbackText(topic.marketing_goal)}</DefinitionItem>

          <dl className="grid grid-cols-2 gap-3">
            <DefinitionItem label="创建时间">
              <TimeText date={topic.created_at} />
            </DefinitionItem>
          </dl>
        </div>
      ) : null}

      <Dialog
        open={confirmArchive}
        onClose={() => setConfirmArchive(false)}
        title="归档选题"
        description="归档后该选题不再进入常规选题流程；此操作可在后续版本恢复。"
        size="sm"
        footer={
          <>
            <Button type="button" variant="secondary" onClick={() => setConfirmArchive(false)}>
              取消
            </Button>
            <Button type="button" variant="danger" loading={archiveMutation.isPending} onClick={onArchive}>
              确认归档
            </Button>
          </>
        }
      >
        <p className="text-sm text-muted-foreground">
          确认归档选题「{topic?.title}」？
        </p>
      </Dialog>
    </Drawer>
  );
}
