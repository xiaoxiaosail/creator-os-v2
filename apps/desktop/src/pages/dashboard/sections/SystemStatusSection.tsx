import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { describeError, isRetryableError } from "../../../shared/api";
import { useIpcQuery } from "../../../shared/hooks";
import { Badge, EmptyState, ErrorState, Skeleton, StatusBadge } from "../../../shared/ui";
import { DASHBOARD_KEYS, fetchBootstrap } from "../dashboard-data";
import { SectionShell } from "./SectionShell";

/** 后端命令尚未覆盖、本卡不伪造在线状态的子系统（docs/03 §3.2 F）。 */
const DEFERRED_SUBSYSTEMS = ["NAS", "文件扫描", "备份", "MCP 服务", "AI 服务商", "后台任务"] as const;

/**
 * F. 系统状态（docs/03 §3.2 F、docs/19 §2）：数据库 / 版本 / 未读通知等 bootstrap 摘要；
 * 未接入的子系统显式标注“未接入”，不展示假的在线 / 正常状态。异常状态明显提示，
 * 但不挤占业务信息区。
 */
export function SystemStatusSection() {
  const { data, isPending, isError, error, refetch } = useIpcQuery(
    DASHBOARD_KEYS.bootstrap,
    fetchBootstrap,
  );

  return (
    <SectionShell
      title="系统状态"
      description="数据库与应用运行摘要"
      action={
        <Link to="/settings/health" className="text-xs text-primary hover:underline">
          系统健康
        </Link>
      }
    >
      {isPending ? (
        <div className="flex flex-col gap-3" aria-label="系统状态加载中">
          <Skeleton lines={2} />
          <Skeleton lines={2} />
        </div>
      ) : isError ? (
        <ErrorState
          message={error ? describeError(error) : "系统状态加载失败"}
          hint="系统状态摘要加载失败，其他分区不受影响。"
          retryable={error ? isRetryableError(error) : false}
          onRetry={() => void refetch()}
        />
      ) : !data ? (
        <EmptyState title="暂无系统状态摘要" description="bootstrap 摘要不可用，可重试或查看系统健康页。" />
      ) : (
        <div className="flex flex-col gap-3">
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <StatusItem label="数据库">
              <StatusBadge status={data.database.reachable ? "storage_online" : "storage_offline"} />
              <span className="text-xs text-muted-foreground">{data.database.engine}</span>
            </StatusItem>
            <StatusItem label="数据库迁移">
              <span className="text-sm text-foreground">
                v{data.database.schema_version}
                <span className="text-xs text-muted-foreground">
                  {" "}
                  · 共 {data.database.migration_count} 项
                </span>
              </span>
              {data.database.failed_migrations > 0 ? (
                <StatusBadge status="stage_blocked" label={`${data.database.failed_migrations} 项失败`} />
              ) : null}
            </StatusItem>
            <StatusItem label="未读通知">
              <span className="text-sm text-foreground">{data.unread_notification_count}</span>
            </StatusItem>
          </div>

          <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
            <span>应用版本 {data.app_version}</span>
            {data.background_checks_deferred ? (
              <span className="text-warning">部分后台检查延迟到系统健康页</span>
            ) : null}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {DEFERRED_SUBSYSTEMS.map((name) => (
              <Badge key={name} variant="neutral">
                {name}：未接入
              </Badge>
            ))}
          </div>
        </div>
      )}
    </SectionShell>
  );
}

function StatusItem({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div aria-label={label} className="flex flex-col gap-1 rounded-lg border border-border px-3 py-2">
      <span className="text-xs text-muted-foreground">{label}</span>
      <div className="flex items-center gap-2">{children}</div>
    </div>
  );
}
