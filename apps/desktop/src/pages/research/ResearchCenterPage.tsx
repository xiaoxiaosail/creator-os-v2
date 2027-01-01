import { useMemo, useState } from "react";
import { useParams, useSearchParams } from "react-router-dom";
import { FileText, FolderOpen, Plus, ShieldCheck } from "lucide-react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Banner,
  Button,
  EmptyState,
  ErrorState,
  Pagination,
  Select,
  Table,
  Tabs,
  TimeText,
} from "../../shared/ui";
import {
  commands,
  type ResearchEvidenceDto,
  type ResearchReportDto,
  type ResearchSourceDto,
  type ResearchTaskDto,
} from "../../ipc/bindings";
import {
  EMPTY_EVIDENCE_FILTERS,
  EMPTY_REPORT_FILTERS,
  EMPTY_SOURCE_FILTERS,
  EMPTY_TASK_FILTERS,
  fetchEvidence,
  fetchProjectOptions,
  fetchReports,
  fetchSources,
  fetchTasks,
  fallbackText,
  GRADE_OPTIONS,
  projectNameMap,
  RESEARCH_KEYS,
  sourceTitleMap,
  TASK_STATUS_OPTIONS,
  taskTitleMap,
} from "../../features/research/research-data";
import {
  GradeBadge,
  ReportStatusBadge,
  TagBadge,
  TaskStatusBadge,
  VerificationBadge,
} from "../../features/research/ResearchBadges";
import { TaskFormDrawer, type TaskFormState } from "../../features/research/TaskFormDrawer";
import { TaskDetailDrawer } from "../../features/research/TaskDetailDrawer";
import { SourceFormDrawer, type SourceFormState } from "../../features/research/SourceFormDrawer";
import { SourceDetailDrawer } from "../../features/research/SourceDetailDrawer";
import { EvidenceFormDrawer } from "../../features/research/EvidenceFormDrawer";
import { ReportFormDrawer } from "../../features/research/ReportFormDrawer";
import { ReportDetailDrawer } from "../../features/research/ReportDetailDrawer";

type TabId = "tasks" | "sources" | "reports" | "evidence";

const TAB_ITEMS: Array<{ id: TabId; label: string }> = [
  { id: "tasks", label: "研究任务" },
  { id: "sources", label: "资料库" },
  { id: "reports", label: "报告" },
  { id: "evidence", label: "证据" },
];

function normalizeTab(value: string | null): TabId {
  if (value === "sources" || value === "reports" || value === "evidence") return value;
  return "tasks";
}

/** 跨表标题映射选项查询（分页上限 100，仅用于列表关联标签解析）。 */
function useTaskTitleOptions() {
  const query = useIpcQuery(["research", "task-title-options"], () =>
    commands.researchTaskList({ page: 1, page_size: 100 }),
  );
  return useMemo(() => taskTitleMap(query.data?.items ?? []), [query.data]);
}

function useSourceTitleOptions() {
  const query = useIpcQuery(["research", "source-title-options"], () =>
    commands.researchSourceList({ page: 1, page_size: 100 }),
  );
  return useMemo(() => sourceTitleMap(query.data?.items ?? []), [query.data]);
}

// ---------------------------------------------------------------------------
// 研究任务页签
// ---------------------------------------------------------------------------

interface TasksPanelProps {
  projectNames: ReadonlyMap<string, string>;
  onDetail: (task: ResearchTaskDto) => void;
  onCreate: () => void;
}

function TasksPanel({ projectNames, onDetail, onCreate }: TasksPanelProps) {
  const [statusFilter, setStatusFilter] = useState<string | null>(null);
  const [page, setPage] = useState(1);

  const query = useIpcQuery(
    RESEARCH_KEYS.tasks({ ...EMPTY_TASK_FILTERS, status: statusFilter }),
    () => fetchTasks({ ...EMPTY_TASK_FILTERS, status: statusFilter }, page),
  );

  const items = query.data?.items ?? [];

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Select
          options={TASK_STATUS_OPTIONS}
          value={statusFilter}
          onChange={(next) => {
            setStatusFilter(next);
            setPage(1);
          }}
          clearable
          placeholder="全部状态"
          aria-label="按任务状态筛选"
          className="w-36"
        />
        <Button type="button" size="sm" onClick={onCreate}>
          <Plus className="h-4 w-4" aria-hidden="true" />
          新建研究任务
        </Button>
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="研究任务加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<ResearchTaskDto>
          columns={[
            { key: "title", title: "标题", render: (task) => <span className="font-medium">{task.title}</span> },
            {
              key: "project_id",
              title: "关联项目",
              render: (task) => fallbackText(projectNames.get(task.project_id)),
            },
            { key: "task_status", title: "状态", render: (task) => <TaskStatusBadge status={task.task_status} /> },
            { key: "updated_at", title: "更新时间", render: (task) => <TimeText date={task.updated_at} /> },
          ]}
          data={items}
          rowKey={(task) => task.id}
          loading={query.isPending}
          onRowClick={onDetail}
          rowActions={(task) => (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={(event) => {
                event.stopPropagation();
                onDetail(task);
              }}
            >
              详情
            </Button>
          )}
          empty={
            <EmptyState
              title={statusFilter ? "没有匹配的研究任务" : "暂无研究任务"}
              description={
                statusFilter
                  ? "当前状态筛选下没有任务，可调整条件后重试。"
                  : "围绕内容项目建立研究问题、目标与范围，沉淀资料与报告。"
              }
              action={
                <Button type="button" size="sm" onClick={onCreate}>
                  新建研究任务
                </Button>
              }
            />
          }
        />
      )}

      {query.data && query.data.total > 0 ? (
        <Pagination page={query.data.page} pageSize={query.data.page_size} total={query.data.total} onPageChange={setPage} />
      ) : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// 资料页签
// ---------------------------------------------------------------------------

interface SourcesPanelProps {
  taskTitles: ReadonlyMap<string, string>;
  onDetail: (source: ResearchSourceDto) => void;
  onCreate: (taskId?: string) => void;
}

function SourcesPanel({ taskTitles, onDetail, onCreate }: SourcesPanelProps) {
  const [page, setPage] = useState(1);

  const query = useIpcQuery(RESEARCH_KEYS.sources(EMPTY_SOURCE_FILTERS), () => fetchSources(EMPTY_SOURCE_FILTERS, page));
  const items = query.data?.items ?? [];

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-end gap-2">
        <Button type="button" size="sm" variant="secondary" onClick={() => onCreate()}>
          <FolderOpen className="h-4 w-4" aria-hidden="true" />
          新增研究资料
        </Button>
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="研究资料加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<ResearchSourceDto>
          columns={[
            { key: "title", title: "标题", render: (source) => <span className="font-medium">{source.title}</span> },
            { key: "source_type", title: "类型", render: (source) => <TagBadge label={source.source_type} /> },
            {
              key: "author",
              title: "作者 / 机构",
              render: (source) => fallbackText(source.author ?? source.publisher),
            },
            {
              key: "research_task_id",
              title: "关联任务",
              render: (source) => fallbackText(taskTitles.get(source.research_task_id)),
            },
            { key: "updated_at", title: "更新时间", render: (source) => <TimeText date={source.updated_at} /> },
          ]}
          data={items}
          rowKey={(source) => source.id}
          loading={query.isPending}
          onRowClick={onDetail}
          rowActions={(source) => (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={(event) => {
                event.stopPropagation();
                onDetail(source);
              }}
            >
              详情
            </Button>
          )}
          empty={
            <EmptyState
              title="暂无研究资料"
              description="登记论文、行业资料、实践案例等出处，资料必须关联研究任务。"
              action={
                <Button type="button" size="sm" variant="secondary" onClick={() => onCreate()}>
                  新增研究资料
                </Button>
              }
            />
          }
        />
      )}

      {query.data && query.data.total > 0 ? (
        <Pagination page={query.data.page} pageSize={query.data.page_size} total={query.data.total} onPageChange={setPage} />
      ) : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// 报告页签
// ---------------------------------------------------------------------------

interface ReportsPanelProps {
  taskTitles: ReadonlyMap<string, string>;
  onDetail: (report: ResearchReportDto) => void;
  onCreate: () => void;
}

function ReportsPanel({ taskTitles, onDetail, onCreate }: ReportsPanelProps) {
  const [page, setPage] = useState(1);

  const query = useIpcQuery(RESEARCH_KEYS.reports(EMPTY_REPORT_FILTERS), () => fetchReports(EMPTY_REPORT_FILTERS, page));
  const items = query.data?.items ?? [];

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-end gap-2">
        <Button type="button" size="sm" onClick={onCreate}>
          <FileText className="h-4 w-4" aria-hidden="true" />
          生成研究报告
        </Button>
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="研究报告加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<ResearchReportDto>
          columns={[
            { key: "title", title: "标题", render: (report) => <span className="font-medium">{report.title}</span> },
            {
              key: "research_task_id",
              title: "关联任务",
              render: (report) => fallbackText(taskTitles.get(report.research_task_id)),
            },
            { key: "report_status", title: "状态", render: (report) => <ReportStatusBadge status={report.report_status} /> },
            {
              key: "version_number",
              title: "版本",
              render: (report) => `v${report.version_number ?? 1}`,
            },
            { key: "updated_at", title: "更新时间", render: (report) => <TimeText date={report.updated_at} /> },
          ]}
          data={items}
          rowKey={(report) => report.id}
          loading={query.isPending}
          onRowClick={onDetail}
          rowActions={(report) => (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={(event) => {
                event.stopPropagation();
                onDetail(report);
              }}
            >
              详情
            </Button>
          )}
          empty={
            <EmptyState
              title="暂无研究报告"
              description="基于研究任务整理摘要、发现、支持 / 反对证据与适用范围，报告须可追溯原始资料。"
              action={
                <Button type="button" size="sm" onClick={onCreate}>
                  生成研究报告
                </Button>
              }
            />
          }
        />
      )}

      {query.data && query.data.total > 0 ? (
        <Pagination page={query.data.page} pageSize={query.data.page_size} total={query.data.total} onPageChange={setPage} />
      ) : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// 证据页签
// ---------------------------------------------------------------------------

interface EvidencePanelProps {
  sourceTitles: ReadonlyMap<string, string>;
  onCreate: () => void;
}

function EvidencePanel({ sourceTitles, onCreate }: EvidencePanelProps) {
  const [gradeFilter, setGradeFilter] = useState<string | null>(null);
  const [page, setPage] = useState(1);

  const query = useIpcQuery(
    RESEARCH_KEYS.evidence({ ...EMPTY_EVIDENCE_FILTERS, grade: gradeFilter }),
    () => fetchEvidence({ ...EMPTY_EVIDENCE_FILTERS, grade: gradeFilter }, page),
  );
  const items = query.data?.items ?? [];

  return (
    <div className="flex flex-col gap-3">
      <Banner
        type="info"
        title="证据分级与核查状态"
        description="A 级学术研究证据、B 级行业研究证据、C 级实践案例；每项证据必须关联具体来源，不得将 AI 推断直接标记为学术证据。研究主张（结论）记录待后端命令接入后展示。"
      />
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Select
          options={GRADE_OPTIONS}
          value={gradeFilter}
          onChange={(next) => {
            setGradeFilter(next);
            setPage(1);
          }}
          clearable
          placeholder="全部分级"
          aria-label="按证据分级筛选"
          className="w-40"
        />
        <Button type="button" size="sm" variant="secondary" onClick={onCreate}>
          <ShieldCheck className="h-4 w-4" aria-hidden="true" />
          登记研究证据
        </Button>
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="研究证据加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<ResearchEvidenceDto>
          columns={[
            { key: "evidence_grade", title: "分级", render: (item) => <GradeBadge grade={item.evidence_grade} /> },
            {
              key: "research_source_id",
              title: "来源资料",
              render: (item) => fallbackText(sourceTitles.get(item.research_source_id)),
            },
            {
              key: "verification_status",
              title: "核查状态",
              render: (item) => <VerificationBadge status={item.verification_status} />,
            },
            {
              key: "methodology",
              title: "研究方法",
              render: (item) => <span className="line-clamp-2 text-muted-foreground">{fallbackText(item.methodology)}</span>,
            },
            { key: "created_at", title: "登记时间", render: (item) => <TimeText date={item.created_at} /> },
          ]}
          data={items}
          rowKey={(item) => item.id}
          loading={query.isPending}
          empty={
            <EmptyState
              title={gradeFilter ? "没有匹配分级的证据" : "暂无研究证据"}
              description="证据关联具体来源并标注分级与核查状态；主张 / 结论关联待后端命令接入。"
              action={
                <Button type="button" size="sm" variant="secondary" onClick={onCreate}>
                  登记研究证据
                </Button>
              }
            />
          }
        />
      )}

      {query.data && query.data.total > 0 ? (
        <Pagination page={query.data.page} pageSize={query.data.page_size} total={query.data.total} onPageChange={setPage} />
      ) : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// 研究中心页面
// ---------------------------------------------------------------------------

/**
 * 研究中心页面（docs/18 §2.2 `/research`、docs/19 §5.1、docs/02 §8 RES-001~004）。
 * 四页签：研究任务 / 资料库 / 报告 / 证据；创建、编辑、详情经抽屉完成。
 */
export function ResearchCenterPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const params = useParams<{ taskId?: string; reportId?: string }>();
  const tab = normalizeTab(searchParams.get("tab"));

  const [taskForm, setTaskForm] = useState<TaskFormState | null>(null);
  const [taskDetailId, setTaskDetailId] = useState<string | null>(params.taskId ?? null);
  const [sourceForm, setSourceForm] = useState<SourceFormState | null>(null);
  const [sourceDetailId, setSourceDetailId] = useState<string | null>(null);
  const [evidenceFormOpen, setEvidenceFormOpen] = useState(false);
  const [reportFormOpen, setReportFormOpen] = useState(false);
  const [reportDetailId, setReportDetailId] = useState<string | null>(params.reportId ?? null);

  const projectQuery = useIpcQuery(RESEARCH_KEYS.projectOptions, fetchProjectOptions);
  const projectNames = useMemo(() => projectNameMap(projectQuery.data?.items ?? []), [projectQuery.data]);
  const taskTitles = useTaskTitleOptions();
  const sourceTitles = useSourceTitleOptions();

  const switchTab = (next: string) => {
    setSearchParams((prev) => {
      const nextParams = new URLSearchParams(prev);
      nextParams.set("tab", next);
      return nextParams;
    });
  };

  const openTaskEdit = (task: ResearchTaskDto) => {
    setTaskDetailId(null);
    setTaskForm({ mode: "edit", task });
  };

  const openSourceEdit = (source: ResearchSourceDto) => {
    setSourceDetailId(null);
    setSourceForm({ mode: "edit", source });
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold text-foreground">研究中心</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          围绕内容项目组织研究任务、沉淀资料与证据，形成可追溯原始来源的研究报告。
        </p>
      </header>

      <Tabs items={TAB_ITEMS} value={tab} onChange={switchTab} aria-label="研究中心页签" />

      <div className="flex-1 overflow-y-auto">
        {tab === "tasks" ? (
          <TasksPanel
            projectNames={projectNames}
            onDetail={(task) => setTaskDetailId(task.id)}
            onCreate={() => setTaskForm({ mode: "create" })}
          />
        ) : null}
        {tab === "sources" ? (
          <SourcesPanel
            taskTitles={taskTitles}
            onDetail={(source) => setSourceDetailId(source.id)}
            onCreate={(taskId) => setSourceForm({ mode: "create", taskId })}
          />
        ) : null}
        {tab === "reports" ? (
          <ReportsPanel
            taskTitles={taskTitles}
            onDetail={(report) => setReportDetailId(report.id)}
            onCreate={() => setReportFormOpen(true)}
          />
        ) : null}
        {tab === "evidence" ? <EvidencePanel sourceTitles={sourceTitles} onCreate={() => setEvidenceFormOpen(true)} /> : null}
      </div>

      <TaskFormDrawer
        key={taskForm && taskForm.mode === "edit" ? taskForm.task.id : "task-create"}
        form={taskForm}
        onClose={() => setTaskForm(null)}
      />
      <TaskDetailDrawer
        taskId={taskDetailId}
        onClose={() => setTaskDetailId(null)}
        onEdit={openTaskEdit}
        onViewSource={(sourceId) => {
          setTaskDetailId(null);
          setSourceDetailId(sourceId);
        }}
        onViewReport={(reportId) => {
          setTaskDetailId(null);
          setReportDetailId(reportId);
        }}
      />

      <SourceFormDrawer
        key={sourceForm && sourceForm.mode === "edit" ? sourceForm.source.id : `source-create-${sourceForm?.mode === "create" ? sourceForm.taskId ?? "" : "none"}`}
        form={sourceForm}
        onClose={() => setSourceForm(null)}
      />
      <SourceDetailDrawer
        sourceId={sourceDetailId}
        onClose={() => setSourceDetailId(null)}
        onEdit={openSourceEdit}
      />

      <EvidenceFormDrawer
        key="evidence-create"
        open={evidenceFormOpen}
        onClose={() => setEvidenceFormOpen(false)}
      />

      <ReportFormDrawer
        key="report-create"
        open={reportFormOpen}
        onClose={() => setReportFormOpen(false)}
      />
      <ReportDetailDrawer
        reportId={reportDetailId}
        taskTitles={taskTitles}
        onClose={() => setReportDetailId(null)}
      />
    </section>
  );
}
