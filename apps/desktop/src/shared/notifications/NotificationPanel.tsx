/**
 * 通知中心抽屉（docs/05 §10.8、docs/18 §2.3、docs/03 §2.2）。
 *
 * - 列表经统一 IPC 查询约定取数；未读 / 已读与全部已读走变更约定并失效缓存；
 * - 单击通知：标记已读 → 跳转关联对象路由（未登记类型不跳转）；
 * - 加载 / 空 / 错误态显式呈现，不用 0 或假值填充。
 */

import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { commands, type AppError, type NotificationEntry, type PageResult } from "../../ipc/bindings";
import { describeError, isRetryableError } from "../api/errors";
import { useIpcMutation, useIpcQuery } from "../hooks";
import { useToast } from "../ui/toast/ToastProvider";
import { Badge } from "../ui/badge/Badge";
import { Button } from "../ui/button/Button";
import { Drawer } from "../ui/drawer/Drawer";
import { EmptyState } from "../ui/empty-state/EmptyState";
import { ErrorState } from "../ui/error-state/ErrorState";
import { SegmentedControl, type SegmentedOption } from "../ui/segmented-control/SegmentedControl";
import { Skeleton } from "../ui/skeleton/Skeleton";
import { TimeText } from "../ui/time-text/TimeText";
import { cn } from "../lib/cn";
import { notificationRoute, notificationTypeMeta } from "./notification-meta";

const PAGE_SIZE = 20;

type Filter = "all" | "unread";

const FILTER_OPTIONS: SegmentedOption[] = [
  { value: "all", label: "全部" },
  { value: "unread", label: "未读" },
];

interface NotificationPanelProps {
  open: boolean;
  onClose: () => void;
}

export function NotificationPanel({ open, onClose }: NotificationPanelProps) {
  const [filter, setFilter] = useState<Filter>("all");
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const toast = useToast();

  const listQuery = useIpcQuery<PageResult<NotificationEntry>>(
    ["system", "notifications", { filter }],
    () => commands.notificationList({ page: 1, page_size: PAGE_SIZE }, filter === "unread" ? true : null),
  );

  const invalidate = {
    queryClient,
    prefixes: [
      ["system", "notifications"],
      ["system", "bootstrap"],
    ],
  };

  const markRead = useIpcMutation((id: string) => commands.notificationMarkRead(id), {
    invalidate,
  });

  const markAllRead = useIpcMutation(() => commands.notificationMarkAllRead(), {
    invalidate,
    onSuccess: () => toast.success("已全部标记为已读"),
  });

  const reportError = (error: AppError) =>
    toast.error(describeError(error), { description: error.trace_id || undefined });

  const items = listQuery.data?.items ?? [];
  const unreadCount = items.filter((item) => !item.read_at).length;

  const openNotification = (item: NotificationEntry) => {
    const route = notificationRoute(item);
    if (!item.read_at) {
      markRead.mutate(item.id, { onError: reportError });
    }
    if (route) {
      onClose();
      navigate(route);
    }
  };

  return (
    <Drawer
      open={open}
      onClose={onClose}
      title="通知中心"
      description="后台任务、审批、素材、备份恢复与系统异常通知"
      width={380}
    >
      <div className="mb-3 flex items-center gap-2">
        <SegmentedControl
          aria-label="通知筛选"
          options={FILTER_OPTIONS}
          value={filter}
          onChange={(value) => setFilter(value as Filter)}
        />
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={unreadCount === 0 || markAllRead.isPending}
          loading={markAllRead.isPending}
          onClick={() => markAllRead.mutate(undefined, { onError: reportError })}
          className="ml-auto"
        >
          全部标为已读
        </Button>
      </div>

      {listQuery.isPending ? (
        <div className="flex flex-col gap-3">
          <Skeleton variant="block" lines={1} className="h-20" />
          <Skeleton variant="block" lines={1} className="h-20" />
          <Skeleton variant="block" lines={1} className="h-20" />
        </div>
      ) : listQuery.error ? (
        <ErrorState
          message={describeError(listQuery.error)}
          code={listQuery.error.code}
          hint="通知列表暂时无法加载，请稍后重试。"
          retryable={isRetryableError(listQuery.error)}
          onRetry={() => void listQuery.refetch()}
        />
      ) : items.length === 0 ? (
        <EmptyState
          title={filter === "unread" ? "没有未读通知" : "暂无通知"}
          description={
            filter === "unread"
              ? "已读通知不会出现在这里；新的后台任务、审批或系统异常会进入未读列表。"
              : "后台任务完成、审批待办、素材导入与系统异常会出现在这里。"
          }
        />
      ) : (
        <ul className="flex flex-col gap-3">
          {items.map((item) => {
            const meta = notificationTypeMeta(item.notification_type);
            const unread = !item.read_at;
            return (
              <li key={item.id}>
                <button
                  type="button"
                  onClick={() => openNotification(item)}
                  aria-label={`查看通知：${item.title}`}
                  className={cn(
                    "flex w-full flex-col gap-1.5 rounded-md border border-border bg-surface p-3 text-left transition-colors hover:bg-surface-2",
                    unread && "border-primary/30",
                  )}
                >
                  <div className="flex items-center gap-2">
                    <Badge variant={meta.variant}>{meta.label}</Badge>
                    {unread ? (
                      <span className="inline-flex items-center gap-1 text-xs font-medium text-primary">
                        <span className="h-1.5 w-1.5 rounded-full bg-primary" aria-hidden="true" />
                        未读
                      </span>
                    ) : null}
                    <TimeText date={item.created_at} className="ml-auto" />
                  </div>
                  <p className="text-sm font-medium text-foreground">{item.title}</p>
                  {item.body ? (
                    <p className="text-xs leading-5 text-muted-foreground">{item.body}</p>
                  ) : null}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Drawer>
  );
}
