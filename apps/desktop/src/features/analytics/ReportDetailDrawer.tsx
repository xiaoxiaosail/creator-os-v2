import type { ReactNode } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Drawer, ErrorState, Skeleton, TimeText } from "../../shared/ui";
import { ANALYTICS_KEYS, fetchReportDetail } from "./analytics-data";

interface ReportDetailDrawerProps {
  reportId: string | null;
  onClose: () => void;
}

function MetaRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 text-xs">
      <span className="shrink-0 text-muted-foreground">{label}</span>
      <span className="text-right text-foreground">{children}</span>
    </div>
  );
}

/**
 * 分析报告详情抽屉（docs/03 §5.8、docs/17 §5.4）：报告元信息、周期、类型与版本列表；
 * 缺失字段显示 —，不填 0；版本内容以原文承载，不二次汇总口径。
 */
export function ReportDetailDrawer({ reportId, onClose }: ReportDetailDrawerProps) {
  const detailQuery = useIpcQuery(
    ANALYTICS_KEYS.reportDetail(reportId ?? ""),
    () => fetchReportDetail(reportId as string),
    { enabled: !!reportId },
  );

  const detail = detailQuery.data ?? null;
  const report = detail?.report ?? null;

  return (
    <Drawer
      open={!!reportId}
      onClose={onClose}
      title={report?.report_name ?? "分析报告详情"}
    >
      {detailQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="报告详情加载中">
          <Skeleton lines={3} />
          <Skeleton variant="block" className="h-24" />
        </div>
      ) : detailQuery.isError ? (
        <ErrorState
          code={detailQuery.error.code}
          message={describeError(detailQuery.error)}
          hint="报告详情加载失败，可重试。"
          retryable={isRetryableError(detailQuery.error)}
          onRetry={() => void detailQuery.refetch()}
        />
      ) : !report ? (
        <p className="text-sm text-muted-foreground">未找到报告。</p>
      ) : (
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-2">
            <MetaRow label="报告类型">
              {report.report_type ?? <span className="text-muted-foreground">—</span>}
            </MetaRow>
            <MetaRow label="账号">
              {report.creator_account_id ?? <span className="text-muted-foreground">—</span>}
            </MetaRow>
            <MetaRow label="平台">
              {report.platform_id ?? <span className="text-muted-foreground">—</span>}
            </MetaRow>
            <MetaRow label="周期">
              {report.period_start ?? "—"} ~ {report.period_end ?? "—"}
            </MetaRow>
            <MetaRow label="创建时间">
              <TimeText date={report.created_at} absolute />
            </MetaRow>
          </div>

          <section className="flex flex-col gap-2">
            <h4 className="text-sm font-medium text-foreground">报告内容</h4>
            <p className="whitespace-pre-wrap text-xs text-secondary">
              {report.report_content ?? <span className="text-muted-foreground">—</span>}
            </p>
          </section>

          <section className="flex flex-col gap-2">
            <h4 className="text-sm font-medium text-foreground">版本记录</h4>
            {(detail?.versions ?? []).length === 0 ? (
              <p className="text-xs text-muted-foreground">—</p>
            ) : (
              <ul className="flex flex-col gap-2">
                {(detail?.versions ?? []).map((version) => (
                  <li key={version.id} className="flex flex-col gap-1 rounded-md border border-border p-2">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-medium">v{version.version_number}</span>
                      <TimeText date={version.created_at} absolute />
                    </div>
                    {version.content ? (
                      <p className="whitespace-pre-wrap text-xs text-secondary">{version.content}</p>
                    ) : (
                      <p className="text-xs text-muted-foreground">—</p>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      )}
    </Drawer>
  );
}
