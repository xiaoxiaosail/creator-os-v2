import { Link } from "react-router-dom";
import { Inbox } from "lucide-react";
import { describeError, isRetryableError } from "../../../shared/api";
import { useIpcQuery } from "../../../shared/hooks";
import { Badge, EmptyState, ErrorState, Skeleton, TimeText } from "../../../shared/ui";
import {
  DASHBOARD_KEYS,
  fetchNotifications,
  notificationTargetRoute,
  type NotificationEntry,
} from "../dashboard-data";
import { SectionShell } from "./SectionShell";

/**
 * A. 今日工作（docs/03 §3.2 A）：待处理事项（通知 / 审批 / AI 结果回传）汇总。
 * 全局任务 / 待办命令尚未交付，本卡只展示后端已有的通知记录；无数据时给引导，不填充假待办。
 */
export function TodayWorkSection() {
  const { data, isPending, isError, error, refetch } = useIpcQuery(
    DASHBOARD_KEYS.notifications,
    fetchNotifications,
  );

  return (
    <SectionShell title="今日工作" description="待处理事项、审批与 AI 结果回传">
      {isPending ? (
        <div className="flex flex-col gap-3" aria-label="今日工作加载中">
          <Skeleton lines={2} />
          <Skeleton lines={2} />
        </div>
      ) : isError ? (
        <ErrorState
          message={error ? describeError(error) : "通知列表加载失败"}
          hint="通知列表加载失败，其他分区不受影响。"
          retryable={error ? isRetryableError(error) : false}
          onRetry={() => void refetch()}
        />
      ) : !data || data.items.length === 0 ? (
        <EmptyState
          icon={<Inbox className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
          title="暂无待处理事项"
          description="项目任务、审批与 AI 结果回传会汇总在这里；可以先进入内容项目开始创作。"
          action={
            <Link to="/projects" className="text-sm text-primary hover:underline">
              查看内容项目
            </Link>
          }
        />
      ) : (
        <ul className="flex flex-col gap-2" aria-label="今日工作列表">
          {data.items.map((notification) => (
            <NotificationRow key={notification.id} notification={notification} />
          ))}
        </ul>
      )}
    </SectionShell>
  );
}

function NotificationRow({ notification }: { notification: NotificationEntry }) {
  const target = notificationTargetRoute(notification);
  const body = (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between gap-3">
        <span className="text-sm font-medium text-foreground">{notification.title}</span>
        <Badge variant="neutral">{notification.notification_type}</Badge>
      </div>
      {notification.body ? (
        <p className="line-clamp-2 text-xs text-muted-foreground">{notification.body}</p>
      ) : null}
      <TimeText date={notification.created_at} className="text-xs" />
    </div>
  );

  if (!target) {
    return <li className="rounded-lg border border-border px-3 py-2">{body}</li>;
  }
  return (
    <li>
      <Link
        to={target}
        className="block rounded-lg border border-border px-3 py-2 transition-colors hover:border-primary/40 hover:bg-primary-soft/30"
      >
        {body}
      </Link>
    </li>
  );
}
