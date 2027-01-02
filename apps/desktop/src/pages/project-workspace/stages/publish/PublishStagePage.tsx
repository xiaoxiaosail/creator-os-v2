import { useMemo, useState, type ReactNode } from "react";
import { useParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../../../shared/hooks";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  ErrorState,
  Input,
  Select,
  Skeleton,
  Table,
  Textarea,
  TimeText,
  useToast,
} from "../../../../shared/ui";
import { ChartCard, LineChart } from "../../../../widgets/charts";
import {
  PUBLISH_KEYS,
  PUBLISH_STATUS_OPTIONS,
  accountNameFor,
  buildTrendData,
  createRecord,
  displayText,
  fetchAccounts,
  fetchPlatforms,
  fetchRecords,
  fetchReport,
  fetchReports,
  fetchSummary,
  metricLabel,
  observationValue,
  platformNameFor,
  publishStatusLabel,
  reportTypeLabel,
  sourceTypeLabel,
  updateRecord,
  type AnalyticsReportDto,
  type PerformanceObservationDto,
  type PublishRecordDto,
} from "../../../../features/publish/publish-data";

/** 记录编辑草稿（发布时间按日期录入，落库归一为 ISO / null；空值不写 0）。 */
interface RecordDraft {
  title: string;
  platformId: string;
  accountId: string;
  contentUrl: string;
  publishedAt: string;
  status: string;
  caption: string;
}

function blankDraft(): RecordDraft {
  return {
    title: "",
    platformId: "",
    accountId: "",
    contentUrl: "",
    publishedAt: "",
    status: "draft",
    caption: "",
  };
}

function draftFromRecord(record: PublishRecordDto): RecordDraft {
  return {
    title: record.title,
    platformId: record.platform_id,
    accountId: record.creator_account_id,
    contentUrl: record.content_url ?? "",
    publishedAt: record.published_at ? record.published_at.slice(0, 10) : "",
    status: record.publish_status,
    caption: record.caption ?? "",
  };
}

/** 发布状态徽标映射；未登记状态回退中性徽标并展示原文案。 */
function statusBadgeVariant(status: string): "warning" | "success" | "neutral" {
  if (status === "published") return "success";
  if (status === "draft") return "warning";
  return "neutral";
}

interface StatCardProps {
  label: string;
  value?: string;
  hint?: string;
  children?: ReactNode;
}

/** 汇总计数卡片（docs/03 §4.13：数字来自后端真实计数，缺失展示 —，不补 0）。 */
function StatCard({ label, value, hint, children }: StatCardProps) {
  return (
    <Card className="gap-0">
      <div className="flex flex-col gap-1">
        <p className="text-xs text-muted-foreground">{label}</p>
        {children ?? (
          <p className="text-lg font-medium text-foreground" aria-label={label}>
            {value}
          </p>
        )}
        {hint ? <p className="text-xs text-muted-foreground">{hint}</p> : null}
      </div>
    </Card>
  );
}

interface ObservationsCardProps {
  observations: PerformanceObservationDto[];
  loading: boolean;
  error: { code?: string; message: string } | null;
  onRetry: () => void;
}

/**
 * 表现观测卡片（docs/03 §4.13、docs/20 §2 ChartCard）：观测表 + 最小趋势图。
 * 缺失 / 文本型观测值不按 0 连线；数据点不足时标注数据受限，不生成推测趋势。
 */
function ObservationsCard({ observations, loading, error, onRetry }: ObservationsCardProps) {
  const trendData = useMemo(() => buildTrendData(observations), [observations]);
  const finiteCount = trendData.filter((point) => point.value != null && Number.isFinite(point.value)).length;
  const insufficient = observations.length > 0 && finiteCount < 2;

  return (
    <ChartCard
      title="表现观测趋势"
      subtitle="按采集时间汇总（观测条目 performance_observations）"
      source="观测数据：performance_observations；缺失值不按 0 连线"
      loading={loading}
      error={error ? { code: error.code, message: error.message, retryable: true, onRetry } : null}
      empty={observations.length === 0}
      emptyTitle="暂无观测数据"
      emptyDescription="还没有可绘图的观测条目；采集快照与观测明细待后端开放列表命令后接线。"
      insufficient={insufficient}
      insufficientNote="数据不足：有效数值点少于 2 个，仅展示当前可计算部分，不生成推测趋势。"
    >
      <LineChart data={trendData} ariaLabel="表现观测趋势图" />
      <Table
        columns={[
          { key: "created_at", title: "时间", render: (row) => <TimeText date={row.created_at} absolute /> },
          { key: "metric_id", title: "指标", render: (row) => metricLabel(row.metric_id) },
          { key: "metric_value", title: "数值", render: (row) => observationValue(row) },
          { key: "source_type", title: "来源", render: (row) => sourceTypeLabel(row.source_type) },
          {
            key: "confidence_note",
            title: "备注",
            render: (row) => displayText(row.confidence_note),
          },
        ]}
        data={observations}
        rowKey={(row) => row.id}
        empty={<EmptyState title="暂无观测条目" description="当前快照下还没有观测值。" />}
      />
    </ChartCard>
  );
}

/**
 * 项目工作台 · 发布与数据阶段（docs/03 §4.12/§4.13、docs/05 发布与数据采集、docs/04 V1.2.3、docs/17 §5.4）：
 * 发布记录登记与编辑、运营汇总计数、采集快照 / 观测明细占位、分析报告列表与纯文本查看。
 * 指标字典管理、导入预演、快照列表无冻结命令：本卡不直连 invoke 自造命令，缺能力显式空态并挂账 W0。
 */
export function PublishStagePage() {
  const { projectId } = useParams<{ projectId: string }>();
  const queryClient = useQueryClient();
  const toast = useToast();

  const recordsQuery = useIpcQuery(PUBLISH_KEYS.records(projectId ?? ""), () => fetchRecords(projectId as string), {
    enabled: !!projectId,
  });
  const summaryQuery = useIpcQuery(PUBLISH_KEYS.summary(projectId ?? ""), () => fetchSummary(projectId as string), {
    enabled: !!projectId,
  });
  const accountsQuery = useIpcQuery(PUBLISH_KEYS.accounts, fetchAccounts);
  const platformsQuery = useIpcQuery(PUBLISH_KEYS.platforms, fetchPlatforms);
  const reportsQuery = useIpcQuery(PUBLISH_KEYS.reports, fetchReports);

  const [selectedRecordId, setSelectedRecordId] = useState<string | null>(null);
  const [draft, setDraft] = useState<RecordDraft | null>(null);
  const [selectedReportId, setSelectedReportId] = useState<string | null>(null);

  const records = recordsQuery.data ?? [];
  const accounts = accountsQuery.data?.items ?? [];
  const platforms = platformsQuery.data ?? [];
  const reports = reportsQuery.data ?? [];
  const summary = summaryQuery.data ?? null;

  const selectedRecord = records.find((record) => record.id === selectedRecordId) ?? null;

  const reportDetailQuery = useIpcQuery(
    PUBLISH_KEYS.report(selectedReportId ?? ""),
    () => fetchReport(selectedReportId as string),
    { enabled: !!selectedReportId },
  );
  const selectedReport: AnalyticsReportDto | null = reportDetailQuery.data?.report ?? null;

  const invalidatePublish = () => {
    queryClient.invalidateQueries({ queryKey: ["publish"] });
  };

  const createRecordMutation = useIpcMutation((vars: Parameters<typeof createRecord>[0]) => createRecord(vars));
  const updateRecordMutation = useIpcMutation((vars: Parameters<typeof updateRecord>[0]) => updateRecord(vars));

  const filteredAccounts = accounts.filter(
    (account) => !draft?.platformId || account.platform_id === draft.platformId,
  );

  const platformOptions = platforms.map((platform) => ({
    value: platform.id,
    label: platform.platform_name,
  }));
  const accountOptions = filteredAccounts.map((account) => ({
    value: account.id,
    label: account.name,
  }));

  const handleSelectRecord = (record: PublishRecordDto) => {
    setSelectedRecordId(record.id);
    setDraft(draftFromRecord(record));
  };

  const handleNewRecord = () => {
    setSelectedRecordId(null);
    setDraft(blankDraft());
  };

  const handleSave = () => {
    if (!projectId || !draft) return;
    const title = draft.title.trim();
    if (!title) {
      toast.error("标题不能为空");
      return;
    }
    if (!draft.platformId) {
      toast.error("请选择发布平台");
      return;
    }
    if (!draft.accountId) {
      toast.error("请选择发布账号");
      return;
    }
    const base = {
      title,
      caption: draft.caption.trim() || null,
      cover_asset_id: null,
      published_at: draft.publishedAt || null,
      platform_content_id: null,
      content_url: draft.contentUrl.trim() || null,
      status: draft.status,
    };

    if (selectedRecord) {
      updateRecordMutation.mutate(
        {
          record_id: selectedRecord.id,
          ...base,
        },
        {
          onSuccess: () => {
            toast.success("发布记录已保存");
            invalidatePublish();
          },
          onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
        },
      );
    } else {
      createRecordMutation.mutate(
        {
          project_id: projectId,
          platform_id: draft.platformId,
          creator_account_id: draft.accountId,
          ...base,
        },
        {
          onSuccess: (created) => {
            toast.success("已创建发布记录");
            invalidatePublish();
            setSelectedRecordId(created.id);
          },
          onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
        },
      );
    }
  };

  if (recordsQuery.isPending) {
    return (
      <div className="flex h-full flex-col gap-3 p-6" aria-label="发布与数据阶段加载中">
        <Skeleton lines={2} className="max-w-md" />
        <Skeleton variant="block" className="w-full" />
      </div>
    );
  }

  if (recordsQuery.isError) {
    const error = recordsQuery.error;
    return (
      <div className="flex h-full items-center justify-center p-6">
        <ErrorState
          code={error.code}
          message={describeError(error)}
          hint="发布记录加载失败，可重试；若项目已归档请返回项目列表。"
          retryable
          onRetry={() => void recordsQuery.refetch()}
        />
      </div>
    );
  }

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold text-foreground">发布与数据</h1>
          <p className="max-w-3xl text-sm text-muted-foreground">
            发布记录登记与编辑、发布后表现观测；缺失字段 / 未采集指标展示 —，不补 0、不伪造指标与趋势。
          </p>
        </div>
        <div className="ml-auto">
          <Button type="button" onClick={handleNewRecord}>
            新建发布记录
          </Button>
        </div>
      </header>

      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <StatCard
          label="发布记录"
          value={summary ? String(summary.record_count) : "—"}
          hint="publish_records"
        />
        <StatCard
          label="采集快照"
          value={summary ? String(summary.snapshot_count) : "—"}
          hint="publish_snapshots"
        />
        <StatCard
          label="观测条目"
          value={summary ? String(summary.observation_count) : "—"}
          hint="performance_observations"
        />
        <StatCard
          label="最近采集时间"
          value="—"
          hint={summary?.latest_collected_at ? undefined : "未采集"}
        >
          {summary?.latest_collected_at ? (
            <TimeText date={summary.latest_collected_at} absolute />
          ) : (
            <p className="text-lg font-medium text-foreground">—</p>
          )}
        </StatCard>
      </div>

      <div className="flex min-h-0 flex-1 flex-col gap-4 lg:flex-row">
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          {records.length === 0 ? (
            <EmptyState
              title="本项目还没有发布记录"
              description="先登记一条发布记录（平台 / 账号 / 链接 / 发布时间 / 状态），发布后再回填表现观测。"
              action={
                <Button type="button" onClick={handleNewRecord}>
                  新建发布记录
                </Button>
              }
            />
          ) : (
            <Table
              columns={[
                {
                  key: "title",
                  title: "标题",
                  render: (row) => (
                    <div className="flex flex-col gap-0.5">
                      <span className="font-medium text-foreground">{displayText(row.title)}</span>
                      {row.caption ? (
                        <span className="text-xs text-muted-foreground">{displayText(row.caption)}</span>
                      ) : null}
                    </div>
                  ),
                },
                {
                  key: "platform_id",
                  title: "平台",
                  render: (row) => platformNameFor(platforms, row.platform_id),
                },
                {
                  key: "creator_account_id",
                  title: "账号",
                  render: (row) => accountNameFor(accounts, row.creator_account_id),
                },
                {
                  key: "content_url",
                  title: "链接",
                  render: (row) =>
                    row.content_url ? (
                      <a
                        href={row.content_url}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="text-primary underline-offset-2 hover:underline"
                      >
                        {displayText(row.content_url)}
                      </a>
                    ) : (
                      "—"
                    ),
                },
                {
                  key: "published_at",
                  title: "发布时间",
                  render: (row) =>
                    row.published_at ? <TimeText date={row.published_at} absolute /> : "—",
                },
                {
                  key: "publish_status",
                  title: "状态",
                  render: (row) => (
                    <Badge variant={statusBadgeVariant(row.publish_status)}>
                      {publishStatusLabel(row.publish_status)}
                    </Badge>
                  ),
                },
              ]}
              data={records}
              rowKey={(row) => row.id}
              onRowClick={handleSelectRecord}
            />
          )}

          <Card className="gap-0">
            <div className="flex flex-col gap-2">
              <h2 className="text-sm font-medium text-foreground">表现观测与趋势</h2>
              <p className="rounded-md border border-warning/40 bg-warning/10 p-2 text-xs text-warning">
                快照列表命令未在 docs/17 §5.4 冻结：当前只能按快照 ID 读取观测，暂不可枚举历史快照与观测明细；
                本卡不直连 invoke 自造命令，指标字典列表命令同属未冻结项，缺口挂账 W0。
              </p>
              <ObservationsCard
                observations={[]}
                loading={false}
                error={null}
                onRetry={() => undefined}
              />
            </div>
          </Card>
        </div>

        <aside className="flex w-full flex-col gap-3 overflow-y-auto rounded-md border border-border p-4 lg:w-1/2">
          {!draft ? (
            <EmptyState title="选择发布记录" description="在左侧选择一条发布记录查看或编辑；或新建一条发布记录。" />
          ) : (
            <div className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-sm font-medium text-foreground">
                  {selectedRecord ? "编辑发布记录" : "新建发布记录"}
                </h2>
                <Badge variant={statusBadgeVariant(draft.status)}>{publishStatusLabel(draft.status)}</Badge>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <label className="flex flex-col gap-1 text-xs text-muted-foreground">
                  发布平台
                  <Select
                    options={platformOptions}
                    value={draft.platformId || null}
                    onChange={(value) => setDraft({ ...draft, platformId: value ?? "", accountId: "" })}
                    aria-label="发布平台"
                    placeholder="请选择平台"
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs text-muted-foreground">
                  发布账号
                  <Select
                    options={accountOptions}
                    value={draft.accountId || null}
                    onChange={(value) => setDraft({ ...draft, accountId: value ?? "" })}
                    aria-label="发布账号"
                    placeholder="请选择账号"
                  />
                </label>
                <label className="col-span-2 flex flex-col gap-1 text-xs text-muted-foreground">
                  标题
                  <Input
                    value={draft.title}
                    onChange={(event) => setDraft({ ...draft, title: event.target.value })}
                    aria-label="记录标题"
                    placeholder="—"
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs text-muted-foreground">
                  发布时间
                  <Input
                    type="date"
                    value={draft.publishedAt}
                    onChange={(event) => setDraft({ ...draft, publishedAt: event.target.value })}
                    aria-label="发布时间"
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs text-muted-foreground">
                  发布状态
                  <Select
                    options={PUBLISH_STATUS_OPTIONS}
                    value={draft.status}
                    onChange={(value) => setDraft({ ...draft, status: value ?? "draft" })}
                    aria-label="发布状态"
                  />
                </label>
                <label className="col-span-2 flex flex-col gap-1 text-xs text-muted-foreground">
                  内容链接
                  <Input
                    value={draft.contentUrl}
                    onChange={(event) => setDraft({ ...draft, contentUrl: event.target.value })}
                    aria-label="内容链接"
                    placeholder="—"
                  />
                </label>
              </div>

              <label className="flex flex-col gap-1 text-xs text-muted-foreground">
                发布配文
                <Textarea
                  rows={3}
                  value={draft.caption}
                  onChange={(event) => setDraft({ ...draft, caption: event.target.value })}
                  aria-label="发布配文"
                />
              </label>

              {selectedRecord ? (
                <dl className="grid grid-cols-2 gap-2 text-xs text-muted-foreground">
                  <dt>平台内容 ID</dt>
                  <dd>{displayText(selectedRecord.platform_content_id)}</dd>
                  <dt>创建时间</dt>
                  <dd>
                    <TimeText date={selectedRecord.created_at} absolute />
                  </dd>
                  <dt>更新时间</dt>
                  <dd>
                    <TimeText date={selectedRecord.updated_at} absolute />
                  </dd>
                </dl>
              ) : null}

              <div className="mt-auto flex justify-end gap-2 pt-2">
                <Button type="button" onClick={handleSave}>
                  保存修改
                </Button>
              </div>
            </div>
          )}

          <div className="flex flex-col gap-2 border-t border-border pt-3">
            <h2 className="text-sm font-medium text-foreground">运营分析报告</h2>
            {reportsQuery.isError ? (
              <ErrorState
                code={reportsQuery.error.code}
                message={describeError(reportsQuery.error)}
                hint="报告列表加载失败，可重试。"
                retryable
                onRetry={() => void reportsQuery.refetch()}
              />
            ) : reports.length === 0 ? (
              <EmptyState title="暂无分析报告" description="还没有运营分析报告；报告内容为纯文本查看，不渲染未清洗 HTML。" />
            ) : (
              <>
                <Table
                  columns={[
                    {
                      key: "report_name",
                      title: "报告名",
                      render: (row) => displayText(row.report_name),
                    },
                    {
                      key: "period",
                      title: "统计周期",
                      render: (row) =>
                        `${displayText(row.period_start)} ~ ${displayText(row.period_end)}`,
                    },
                    {
                      key: "report_type",
                      title: "类型",
                      render: (row) => reportTypeLabel(row.report_type),
                    },
                    {
                      key: "created_at",
                      title: "创建时间",
                      render: (row) => <TimeText date={row.created_at} absolute />,
                    },
                  ]}
                  data={reports}
                  rowKey={(row) => row.id}
                  onRowClick={(row) => setSelectedReportId(row.id)}
                />
                {selectedReport ? (
                  <div className="flex flex-col gap-2 rounded-md border border-border p-3">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-medium text-foreground">
                        {displayText(selectedReport.report_name)}
                      </span>
                      <Badge variant="neutral">{reportTypeLabel(selectedReport.report_type)}</Badge>
                    </div>
                    <p className="text-xs text-muted-foreground">
                      统计周期：{displayText(selectedReport.period_start)} ~{" "}
                      {displayText(selectedReport.period_end)}
                    </p>
                    <p className="whitespace-pre-wrap text-xs text-foreground">
                      {displayText(selectedReport.report_content)}
                    </p>
                  </div>
                ) : null}
              </>
            )}
          </div>
        </aside>
      </div>
    </section>
  );
}
