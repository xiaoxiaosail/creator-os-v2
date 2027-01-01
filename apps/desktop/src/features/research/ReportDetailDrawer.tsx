import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { commands, type ResearchReportDto, type ReviewResearchReportPayload } from "../../ipc/bindings";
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
  VersionSwitcher,
} from "../../shared/ui";
import {
  fallbackText,
  fetchReport,
  INVALIDATION_PREFIXES,
  RESEARCH_KEYS,
} from "./research-data";
import { ReportStatusBadge } from "./ResearchBadges";

interface ReportDetailDrawerProps {
  reportId: string | null;
  onClose: () => void;
  taskTitles: ReadonlyMap<string, string>;
}

/** 报告终态：已通过后不再受理审核动作（对齐后端终态口径）。 */
function isApproved(status: string): boolean {
  return status === "approved";
}

/** 研究报告详情抽屉（docs/19 §5.1：版本 · 内容 · 核查状态 · 引用来源）。 */
export function ReportDetailDrawer({ reportId, onClose, taskTitles }: ReportDetailDrawerProps) {
  const queryClient = useQueryClient();
  const [confirmReject, setConfirmReject] = useState(false);

  const reportQuery = useIpcQuery(
    reportId ? RESEARCH_KEYS.reportDetail(reportId) : ["research", "report-detail", "disabled"],
    () => fetchReport(reportId ?? ""),
    { enabled: Boolean(reportId) },
  );

  const reviewMutation = useIpcMutation(
    (payload: ReviewResearchReportPayload) => commands.researchReportReview(payload),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  if (!reportId) return null;

  const report: ResearchReportDto | undefined = reportQuery.data;
  const approved = report ? isApproved(report.report_status) : false;
  const taskTitle = report ? taskTitles.get(report.research_task_id) ?? null : null;
  const versionNumber = report?.version_number ?? 1;
  const versions = report
    ? [
        {
          id: report.current_version_id ?? report.id,
          label: `v${versionNumber}`,
          createdAt: report.updated_at,
          isCurrent: true,
        },
      ]
    : [];

  const onReview = (approvedFlag: boolean) => {
    if (!report) return;
    reviewMutation.mutate({ id: report.id, expected_revision: report.revision, approved: approvedFlag });
  };

  return (
    <Drawer
      open
      onClose={onClose}
      title={report?.title ?? "研究报告详情"}
      description={report ? `更新于 ${report.updated_at}` : undefined}
      width={520}
      footer={
        report ? (
          <>
            <Button
              type="button"
              variant="danger"
              disabled={approved || reviewMutation.isPending}
              onClick={() => setConfirmReject(true)}
            >
              驳回
            </Button>
            <Button
              type="button"
              disabled={approved || reviewMutation.isPending}
              loading={reviewMutation.isPending}
              onClick={() => onReview(true)}
            >
              审核通过
            </Button>
          </>
        ) : null
      }
    >
      {reportQuery.isPending ? (
        <Skeleton lines={5} />
      ) : reportQuery.error ? (
        <ErrorState
          message={describeError(reportQuery.error)}
          code={reportQuery.error.code}
          retryable={isRetryableError(reportQuery.error)}
          onRetry={() => void reportQuery.refetch()}
          hint="研究报告加载失败，可重试或返回列表后重新打开。"
        />
      ) : report ? (
        <div className="flex flex-col gap-4">
          {reviewMutation.error ? (
            <Banner type="danger" title="审核操作失败" description={describeError(reviewMutation.error)} />
          ) : null}

          <dl className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-0.5">
              <dt className="text-xs text-muted-foreground">状态</dt>
              <dd className="text-sm text-foreground">
                <ReportStatusBadge status={report.report_status} />
              </dd>
            </div>
            <div className="flex flex-col gap-0.5">
              <dt className="text-xs text-muted-foreground">关联任务</dt>
              <dd className="text-sm text-foreground">{fallbackText(taskTitle)}</dd>
            </div>
            <div className="flex flex-col gap-0.5">
              <dt className="text-xs text-muted-foreground">更新时间</dt>
              <dd className="text-sm text-foreground">
                <TimeText date={report.updated_at} />
              </dd>
            </div>
          </dl>

          <div className="flex flex-col gap-1.5">
            <label className="text-xs text-muted-foreground">报告版本</label>
            {/* 后端未暴露历史版本列表 / 切换命令，此处仅展示当前版本（见偏离申报）。 */}
            <VersionSwitcher versions={versions} value={versions[0]?.id ?? null} onSelect={() => undefined} disabled />
          </div>

          <div className="flex flex-col gap-1.5">
            <h3 className="text-sm font-medium text-foreground">报告正文</h3>
            <p className="whitespace-pre-wrap text-sm text-foreground">{fallbackText(report.content)}</p>
          </div>
        </div>
      ) : null}

      <Dialog
        open={confirmReject}
        onClose={() => setConfirmReject(false)}
        title="驳回报告"
        description="驳回后报告回到待修改状态，可调整后重新提交审核。"
        size="sm"
        footer={
          <>
            <Button type="button" variant="secondary" onClick={() => setConfirmReject(false)}>
              取消
            </Button>
            <Button
              type="button"
              variant="danger"
              loading={reviewMutation.isPending}
              onClick={() => {
                setConfirmReject(false);
                onReview(false);
              }}
            >
              确认驳回
            </Button>
          </>
        }
      >
        <p className="text-sm text-muted-foreground">确认驳回报告「{report?.title}」？</p>
      </Dialog>
    </Drawer>
  );
}
