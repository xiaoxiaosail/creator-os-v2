import { RefreshCw } from "lucide-react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Badge,
  Button,
  Card,
  ErrorState,
  TimeText,
} from "../../shared/ui";
import {
  SYSTEM_KEYS,
  fetchHealth,
  healthItemLabel,
  healthStatusMeta,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

/** 系统健康页（docs/18 §4.3、docs/17 §5.1）：固定 5 项健康快照；disabled 项明示原因。 */
export function HealthPage() {
  const healthQuery = useIpcQuery(SYSTEM_KEYS.health, fetchHealth);
  const items = healthQuery.data?.items ?? [];

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="系统健康"
        description="固定 5 项健康检查；未启用的检查项会展示原因。"
        action={
          <Button
            size="sm"
            variant="secondary"
            loading={healthQuery.isPending}
            onClick={() => void healthQuery.refetch()}
          >
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            刷新
          </Button>
        }
      />

      {healthQuery.error ? (
        <ErrorState
          message={describeError(healthQuery.error)}
          code={healthQuery.error.code}
          hint="健康快照加载失败，可重试。"
          retryable={isRetryableError(healthQuery.error)}
          onRetry={() => void healthQuery.refetch()}
        />
      ) : (
        <>
          {healthQuery.data ? (
            <p className="text-xs text-secondary">
              快照时间：<TimeText date={healthQuery.data.checked_at} absolute />
            </p>
          ) : null}
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
            {items.map((item) => {
              const meta = healthStatusMeta(item.status);
              return (
                <Card key={item.name} className="px-4 py-3">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-medium text-foreground">
                      {healthItemLabel(item.name)}
                    </span>
                    <Badge variant={meta.tone}>{meta.label}</Badge>
                  </div>
                  <p className="mt-1.5 text-xs text-secondary">{item.detail ?? "—"}</p>
                  <p className="mt-1 text-xs text-muted-foreground">
                    {item.latency_ms != null ? `探测耗时 ${item.latency_ms} ms` : "未执行探测"}
                  </p>
                </Card>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
}
