import { useMemo, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Button,
  Card,
  EmptyState,
  ErrorState,
  Input,
  MetricValue,
  Select,
  Skeleton,
  Table,
  Tabs,
  TimeText,
} from "../../shared/ui";
import { BarChart, ChartCard, LineChart, PieChart } from "../../widgets/charts";
import type { ProjectDto } from "../../ipc/bindings";
import {
  ANALYTICS_KEYS,
  accountOptionsFromRecords,
  fetchProjectOptions,
  fetchRecords,
  fetchReports,
  fetchSummary,
  groupRecordsByAccount,
  groupRecordsByPlatform,
  groupRecordsByStatus,
  platformOptions,
  recordsByDay,
  type AccountBucket,
  type AnalyticsReportDto,
  type PublishRecordDto,
  type OpsSummaryDto,
} from "../../features/analytics/analytics-data";
import { RecordsTable } from "../../features/analytics/RecordsTable";
import { ReportDetailDrawer } from "../../features/analytics/ReportDetailDrawer";

type TabId =
  | "overview"
  | "content"
  | "account"
  | "publish"
  | "conversion"
  | "trend"
  | "review";

const TAB_ITEMS: Array<{ id: TabId; label: string }> = [
  { id: "overview", label: "概览" },
  { id: "content", label: "内容表现" },
  { id: "account", label: "账号表现" },
  { id: "publish", label: "发布分析" },
  { id: "conversion", label: "转化分析" },
  { id: "trend", label: "趋势分析" },
  { id: "review", label: "异常与复盘" },
];

function normalizeTab(value: string | null): TabId {
  return TAB_ITEMS.some((item) => item.id === value) ? (value as TabId) : "overview";
}

const RECORD_SOURCE = "publish_record_list / analytics_summary_get";

/** 页面级加载骨架。 */
function LoadingBlock({ label }: { label: string }) {
  return (
    <div className="flex flex-col gap-3" aria-label={label}>
      <Skeleton lines={2} className="max-w-md" />
      <Skeleton variant="block" className="w-full" />
    </div>
  );
}

interface RecordFilters {
  platform: string | null;
  account: string | null;
  from: string;
  to: string;
}

function applyRecordFilters(records: PublishRecordDto[], filters: RecordFilters): PublishRecordDto[] {
  return records.filter((record) => {
    if (filters.platform && record.platform_id !== filters.platform) return false;
    if (filters.account && record.creator_account_id !== filters.account) return false;
    const day = record.published_at?.slice(0, 10);
    if (filters.from && (!day || day < filters.from)) return false;
    if (filters.to && (!day || day > filters.to)) return false;
    return true;
  });
}

/** 概览面板：库内计数与最近采集时间；计数来自后端汇总命令，不前端加总估算。 */
function OverviewPanel({ summary }: { summary: OpsSummaryDto | null }) {
  const buckets = [
    { label: "发布记录", value: summary?.record_count ?? null },
    { label: "采集快照", value: summary?.snapshot_count ?? null },
    { label: "观测记录", value: summary?.observation_count ?? null },
  ];
  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Card className="gap-1">
          <p className="text-xs text-muted-foreground">发布记录</p>
          <MetricValue value={summary?.record_count ?? null} />
        </Card>
        <Card className="gap-1">
          <p className="text-xs text-muted-foreground">采集快照</p>
          <MetricValue value={summary?.snapshot_count ?? null} />
        </Card>
        <Card className="gap-1">
          <p className="text-xs text-muted-foreground">观测记录</p>
          <MetricValue value={summary?.observation_count ?? null} />
        </Card>
        <Card className="gap-1">
          <p className="text-xs text-muted-foreground">最近采集</p>
          {summary?.latest_collected_at ? (
            <TimeText date={summary.latest_collected_at} absolute />
          ) : (
            <span className="text-muted-foreground">未采集</span>
          )}
        </Card>
      </div>

      <ChartCard
        title="运营概览计数"
        subtitle="时间窗：库内全量记录；口径以后端汇总命令为准"
        source={RECORD_SOURCE}
      >
        <BarChart
          data={buckets.map((bucket) => ({ label: bucket.label, value: bucket.value ?? 0 }))}
          ariaLabel="运营概览计数柱状图"
        />
      </ChartCard>
    </div>
  );
}

/** 内容表现面板：按平台的记录分布与发布明细；观测指标待快照列表开放后接入。 */
function ContentPanel({ records }: { records: PublishRecordDto[] }) {
  const byPlatform = groupRecordsByPlatform(records);
  return (
    <div className="flex flex-col gap-4">
      <ChartCard
        title="按平台的发布记录"
        subtitle="原始数据：发布记录列表；标准化口径：记录条数"
        source={RECORD_SOURCE}
      >
        {byPlatform.length === 0 ? (
          <EmptyState title="暂无平台记录" description="当前筛选条件下还没有发布记录。" />
        ) : (
          <BarChart data={byPlatform} ariaLabel="按平台的发布记录柱状图" />
        )}
      </ChartCard>
      <RecordsTable
        records={records}
        loading={false}
        empty={<EmptyState title="暂无发布记录" description="当前筛选条件下还没有发布记录。" />}
      />
      <p className="text-xs text-muted-foreground">
        内容观测指标（播放、互动等）按采集快照归集；快照列表 / 观测全局浏览命令未开放前，本页不展示指标曲线。
      </p>
    </div>
  );
}

/** 账号表现面板：按账号的记录数分布；账号维度观测指标待观测数据开放。 */
function AccountPanel({ records }: { records: PublishRecordDto[] }) {
  const byAccount = groupRecordsByAccount(records);
  return (
    <div className="flex flex-col gap-4">
      <ChartCard
        title="按账号的发布记录"
        subtitle="原始数据：发布记录列表；标准化口径：记录条数"
        source={RECORD_SOURCE}
      >
        {byAccount.length === 0 ? (
          <EmptyState title="暂无账号记录" description="当前筛选条件下还没有可归属账号的发布记录。" />
        ) : (
          <BarChart data={byAccount.map((a) => ({ label: a.label, value: a.count }))} ariaLabel="按账号的发布记录柱状图" />
        )}
      </ChartCard>
      <Table<AccountBucket>
        columns={[
          { key: "label", title: "账号", render: (row) => row.label },
          { key: "count", title: "发布记录数", render: (row) => String(row.count) },
        ]}
        data={byAccount}
        rowKey={(row) => row.accountId}
        empty={<EmptyState title="暂无账号记录" description="当前筛选条件下还没有可归属账号的发布记录。" />}
      />
    </div>
  );
}

/** 发布分析面板：状态分布与发布明细。 */
function PublishPanel({ records }: { records: PublishRecordDto[] }) {
  const byStatus = groupRecordsByStatus(records);
  return (
    <div className="flex flex-col gap-4">
      <ChartCard
        title="发布状态分布"
        subtitle="原始数据：发布记录列表；口径：各状态记录条数"
        source={RECORD_SOURCE}
      >
        {byStatus.length === 0 ? (
          <EmptyState title="暂无发布记录" description="当前筛选条件下还没有发布记录。" />
        ) : (
          <PieChart data={byStatus} ariaLabel="发布状态分布环形图" />
        )}
      </ChartCard>
      <RecordsTable
        records={records}
        loading={false}
        empty={<EmptyState title="暂无发布记录" description="当前筛选条件下还没有发布记录。" />}
      />
    </div>
  );
}

/** 转化分析面板：观测指标未开放，显式空态，不填 0、不伪造转化漏斗。 */
function ConversionPanel() {
  return (
    <EmptyState
      title="转化指标未采集"
      description="观测值按采集快照归集；当前未开放快照列表 / 观测全局浏览命令，转化率、互动转化等指标待后端开放后展示。当前不填充估算值或默认漏斗。"
    />
  );
}

/** 趋势分析面板：当前仅展示发布记录时间趋势；互动 / 涨粉趋势待观测数据开放。 */
function TrendPanel({ records }: { records: PublishRecordDto[] }) {
  const byDay = recordsByDay(records);
  return (
    <div className="flex flex-col gap-4">
      <ChartCard
        title="发布时间趋势"
        subtitle="时间窗：按发布日期；口径：当日发布记录条数"
        source={RECORD_SOURCE}
      >
        {byDay.length === 0 ? (
          <EmptyState title="暂无发布时间记录" description="当前筛选条件下还没有带发布时间的记录。" />
        ) : (
          <LineChart data={byDay} ariaLabel="发布时间趋势折线图" />
        )}
      </ChartCard>
      <p className="text-xs text-muted-foreground">
        播放、互动、涨粉等观测趋势依赖快照观测数据；快照 / 观测浏览命令开放后，本页将补充对应时间线。
      </p>
    </div>
  );
}

/** 异常与复盘面板：分析报告列表与详情；报告创建表单待后续卡开放。 */
function ReviewPanel({
  reports,
  onSelect,
}: {
  reports: AnalyticsReportDto[];
  onSelect: (reportId: string) => void;
}) {
  return (
    <Table<AnalyticsReportDto>
      columns={[
        { key: "report_name", title: "报告名称", render: (r) => <span className="font-medium">{r.report_name}</span> },
        { key: "report_type", title: "类型", render: (r) => r.report_type ?? <span className="text-muted-foreground">—</span> },
        { key: "creator_account_id", title: "账号", render: (r) => r.creator_account_id ?? <span className="text-muted-foreground">—</span> },
        {
          key: "period",
          title: "周期",
          render: (r) => `${r.period_start ?? "—"} ~ ${r.period_end ?? "—"}`,
        },
        { key: "created_at", title: "创建时间", render: (r) => <TimeText date={r.created_at} absolute /> },
      ]}
      data={reports}
      rowKey={(r) => r.id}
      onRowClick={(r) => onSelect(r.id)}
      empty={<EmptyState title="暂无复盘报告" description="当前筛选条件下还没有分析报告。" />}
    />
  );
}

/**
 * 运营分析中心页面（docs/18 `/operations`、docs/03 §5.8、docs/17 §5.4）：
 * 概览 / 内容表现 / 账号表现 / 发布分析 / 转化分析 / 趋势分析 / 异常与复盘；
 * 数据经统一 IPC 封装取数，缺失值显示 —，不伪造趋势、概率或汇总。
 */
export function AnalyticsCenterPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const tab = normalizeTab(searchParams.get("tab"));

  const [projectId, setProjectId] = useState<string | null>(null);
  const [accountId, setAccountId] = useState<string | null>(null);
  const [platform, setPlatform] = useState<string | null>(null);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [selectedReportId, setSelectedReportId] = useState<string | null>(null);

  const projectQuery = useIpcQuery(["analytics", "project-options"], fetchProjectOptions);
  const projectOptions = useMemo(
    () =>
      (projectQuery.data?.items ?? []).map((project: ProjectDto) => ({
        value: project.id,
        label: project.project_name,
      })),
    [projectQuery.data],
  );

  const summaryQuery = useIpcQuery(ANALYTICS_KEYS.summary({ projectId }), () =>
    fetchSummary({ project_id: projectId }),
  );
  const recordsQuery = useIpcQuery(ANALYTICS_KEYS.records({ projectId }), () =>
    fetchRecords({ project_id: projectId }),
  );
  const reportsQuery = useIpcQuery(ANALYTICS_KEYS.reports({ accountId }), () =>
    fetchReports({ creator_account_id: accountId }),
  );

  const allRecords = recordsQuery.data ?? [];
  const filters: RecordFilters = { platform, account: accountId, from, to };
  const records = useMemo(() => applyRecordFilters(allRecords, filters), [allRecords, platform, accountId, from, to]);
  const reports = reportsQuery.data ?? [];

  const accountOptions = accountOptionsFromRecords(allRecords);
  const platformOpts = platformOptions(allRecords);

  const switchTab = (next: string) => {
    setSearchParams((prev) => {
      const params = new URLSearchParams(prev);
      params.set("tab", next);
      return params;
    });
  };

  const recordsError = recordsQuery.isError ? (
    <ErrorState
      code={recordsQuery.error.code}
      message={describeError(recordsQuery.error)}
      hint="发布记录加载失败，可重试。"
      retryable={isRetryableError(recordsQuery.error)}
      onRetry={() => void recordsQuery.refetch()}
    />
  ) : null;

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold text-foreground">运营分析</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          查看发布记录、账号与内容表现、发布趋势与复盘报告；观测指标按快照采集，未采集或缺失项显示 —，不做估算或强行归因。
        </p>
      </header>

      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={projectOptions}
          value={projectId}
          onChange={setProjectId}
          clearable
          placeholder="选择项目"
          aria-label="按项目筛选"
          className="w-48"
        />
        <Select
          options={accountOptions}
          value={accountId}
          onChange={setAccountId}
          clearable
          placeholder="全部账号"
          aria-label="按账号筛选"
          className="w-44"
        />
        <Select
          options={platformOpts}
          value={platform}
          onChange={setPlatform}
          clearable
          placeholder="全部平台"
          aria-label="按平台筛选"
          className="w-36"
        />
        <Input
          type="date"
          value={from}
          onChange={(event) => setFrom(event.target.value)}
          aria-label="起始日期"
          className="w-36"
        />
        <Input
          type="date"
          value={to}
          onChange={(event) => setTo(event.target.value)}
          aria-label="结束日期"
          className="w-36"
        />
        {(from || to || platform || accountId) ? (
          <Button
            type="button"
            variant="secondary"
            onClick={() => {
              setAccountId(null);
              setPlatform(null);
              setFrom("");
              setTo("");
            }}
          >
            清除筛选
          </Button>
        ) : null}
      </div>

      <Tabs items={TAB_ITEMS} value={tab} onChange={switchTab} aria-label="运营分析页签" />

      <div className="flex-1 overflow-y-auto">
        {tab === "overview" ? (
          summaryQuery.isPending ? (
            <LoadingBlock label="运营概览加载中" />
          ) : summaryQuery.isError ? (
            <ErrorState
              code={summaryQuery.error.code}
              message={describeError(summaryQuery.error)}
              hint="运营汇总加载失败，可重试。"
              retryable={isRetryableError(summaryQuery.error)}
              onRetry={() => void summaryQuery.refetch()}
            />
          ) : (
            <OverviewPanel summary={summaryQuery.data ?? null} />
          )
        ) : recordsQuery.isPending ? (
          <LoadingBlock label="发布记录加载中" />
        ) : recordsError ? (
          recordsError
        ) : tab === "content" ? (
          <ContentPanel records={records} />
        ) : tab === "account" ? (
          <AccountPanel records={records} />
        ) : tab === "publish" ? (
          <PublishPanel records={records} />
        ) : tab === "conversion" ? (
          <ConversionPanel />
        ) : tab === "trend" ? (
          <TrendPanel records={records} />
        ) : reportsQuery.isPending ? (
          <LoadingBlock label="复盘报告加载中" />
        ) : reportsQuery.isError ? (
          <ErrorState
            code={reportsQuery.error.code}
            message={describeError(reportsQuery.error)}
            hint="复盘报告加载失败，可重试。"
            retryable={isRetryableError(reportsQuery.error)}
            onRetry={() => void reportsQuery.refetch()}
          />
        ) : (
          <ReviewPanel reports={reports} onSelect={setSelectedReportId} />
        )}
      </div>

      <ReportDetailDrawer reportId={selectedReportId} onClose={() => setSelectedReportId(null)} />
    </section>
  );
}
