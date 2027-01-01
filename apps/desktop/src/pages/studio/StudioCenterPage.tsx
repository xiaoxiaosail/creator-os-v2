import { useMemo, useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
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
  STATUS_OPTIONS,
  STUDIO_KEYS,
  fallbackText,
  fetchProjectOptions,
  fetchScripts,
  fetchStoryboards,
  formatDuration,
  plainTextCount,
  projectNameMap,
  scriptStageHref,
  storyboardStageHref,
  type ProjectDto,
  type ScriptDto,
  type StoryboardVersionDto,
} from "../../features/studio/studio-data";
import { StudioStatusBadge } from "../../features/studio/StudioBadges";

type TabId = "scripts" | "storyboards" | "pending";

const TAB_ITEMS: Array<{ id: TabId; label: string }> = [
  { id: "scripts", label: "全部文案" },
  { id: "storyboards", label: "分镜" },
  { id: "pending", label: "待审核" },
];

function normalizeTab(value: string | null): TabId {
  if (value === "storyboards" || value === "pending") return value;
  return "scripts";
}

/** 项目下拉选项（id → 名称）。 */
function projectOptionsOf(projects: ProjectDto[]): { value: string; label: string }[] {
  return projects.map((project) => ({ value: project.id, label: project.project_name }));
}

// ---------------------------------------------------------------------------
// 文案页签
// ---------------------------------------------------------------------------

interface ScriptsPanelProps {
  projects: ProjectDto[];
  projectNames: ReadonlyMap<string, string>;
}

function ScriptsPanel({ projects, projectNames }: ScriptsPanelProps) {
  const navigate = useNavigate();
  const [projectFilter, setProjectFilter] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<string | null>(null);
  const [page, setPage] = useState(1);

  const query = useIpcQuery(
    STUDIO_KEYS.scripts({ projectId: projectFilter, status: statusFilter }),
    () => fetchScripts({ projectId: projectFilter, status: statusFilter }, page),
  );

  const items = useMemo(() => {
    const source = query.data?.items ?? [];
    return statusFilter ? source.filter((script) => script.script_status === statusFilter) : source;
  }, [query.data, statusFilter]);

  const openScript = (script: ScriptDto) => {
    navigate(scriptStageHref(script.project_id, script.current_version_id));
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={projectOptionsOf(projects)}
          value={projectFilter}
          onChange={(next) => {
            setProjectFilter(next);
            setPage(1);
          }}
          clearable
          placeholder="全部项目"
          aria-label="按项目筛选"
          className="w-44"
        />
        <Select
          options={STATUS_OPTIONS}
          value={statusFilter}
          onChange={(next) => {
            setStatusFilter(next);
            setPage(1);
          }}
          clearable
          placeholder="全部状态"
          aria-label="按状态筛选"
          className="w-36"
        />
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="文案列表加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<ScriptDto>
          columns={[
            { key: "title", title: "标题", render: (script) => <span className="font-medium">{script.title}</span> },
            {
              key: "project_id",
              title: "关联项目",
              render: (script) => fallbackText(projectNames.get(script.project_id)),
            },
            {
              key: "version_number",
              title: "当前版本",
              render: (script) => (script.version_number != null ? `v${script.version_number}` : "—"),
            },
            {
              key: "plain_text",
              title: "字数",
              render: (script) => plainTextCount(script.plain_text),
            },
            { key: "script_status", title: "状态", render: (script) => <StudioStatusBadge status={script.script_status} /> },
            { key: "updated_at", title: "更新时间", render: (script) => <TimeText date={script.updated_at} /> },
          ]}
          data={items}
          rowKey={(script) => script.id}
          loading={query.isPending}
          onRowClick={openScript}
          rowActions={(script) => (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={(event) => {
                event.stopPropagation();
                openScript(script);
              }}
            >
              定位
            </Button>
          )}
          empty={
            <EmptyState
              title={projectFilter || statusFilter ? "没有匹配的文案" : "暂无文案"}
              description={
                projectFilter || statusFilter
                  ? "当前项目 / 状态筛选下没有文案，可调整条件后重试。"
                  : "围绕内容项目撰写文案，版本记录与对比在项目工作台文案阶段完成。"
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
// 分镜页签
// ---------------------------------------------------------------------------

interface StoryboardsPanelProps {
  projects: ProjectDto[];
  projectNames: ReadonlyMap<string, string>;
}

function StoryboardsPanel({ projects, projectNames }: StoryboardsPanelProps) {
  const navigate = useNavigate();
  const [projectFilter, setProjectFilter] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<string | null>(null);
  const [page, setPage] = useState(1);

  const query = useIpcQuery(
    STUDIO_KEYS.storyboards({ projectId: projectFilter, status: statusFilter }),
    () => fetchStoryboards({ projectId: projectFilter, status: statusFilter }, page),
  );

  const items = useMemo(() => {
    const source = query.data?.items ?? [];
    return statusFilter ? source.filter((item) => item.storyboard_status === statusFilter) : source;
  }, [query.data, statusFilter]);

  const openStoryboard = (storyboard: StoryboardVersionDto) => {
    navigate(storyboardStageHref(storyboard.project_id, storyboard.id));
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={projectOptionsOf(projects)}
          value={projectFilter}
          onChange={(next) => {
            setProjectFilter(next);
            setPage(1);
          }}
          clearable
          placeholder="全部项目"
          aria-label="按项目筛选"
          className="w-44"
        />
        <Select
          options={STATUS_OPTIONS}
          value={statusFilter}
          onChange={(next) => {
            setStatusFilter(next);
            setPage(1);
          }}
          clearable
          placeholder="全部状态"
          aria-label="按状态筛选"
          className="w-36"
        />
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="分镜列表加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<StoryboardVersionDto>
          columns={[
            {
              key: "project_id",
              title: "所属项目",
              render: (item) => fallbackText(projectNames.get(item.project_id)),
            },
            {
              key: "version_number",
              title: "版本",
              render: (item) => `v${item.version_number}`,
            },
            {
              // 列表摘要不带镜头计数（shots 为空数组），缺失展示 —，不按 0 计。
              key: "shots",
              title: "镜头数",
              render: (item) => (item.shots.length > 0 ? String(item.shots.length) : "—"),
            },
            {
              key: "total_duration_ms",
              title: "总时长",
              render: (item) => formatDuration(item.total_duration_ms),
            },
            {
              key: "storyboard_status",
              title: "状态",
              render: (item) => <StudioStatusBadge status={item.storyboard_status} />,
            },
            { key: "created_at", title: "创建时间", render: (item) => <TimeText date={item.created_at} /> },
          ]}
          data={items}
          rowKey={(item) => item.id}
          loading={query.isPending}
          onRowClick={openStoryboard}
          rowActions={(item) => (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={(event) => {
                event.stopPropagation();
                openStoryboard(item);
              }}
            >
              定位
            </Button>
          )}
          empty={
            <EmptyState
              title={projectFilter || statusFilter ? "没有匹配的分镜" : "暂无分镜"}
              description={
                projectFilter || statusFilter
                  ? "当前项目 / 状态筛选下没有分镜，可调整条件后重试。"
                  : "基于文案版本创建分镜，镜头编辑与版本管理在项目工作台分镜阶段完成。"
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
// 待审核页签
// ---------------------------------------------------------------------------

/**
 * 待审核内容来自 AI 产出物审核与执行前审批链路；对应后端命令随 W3 阶段卡接入，
 * 本页不调用未接入命令、不填充占位条目（docs/03 §5.5、docs/18 §4.1 `?tab=pending`）。
 */
function PendingPanel() {
  return (
    <div className="flex flex-col gap-3">
      <Banner
        type="info"
        title="待审核内容"
        description="AI 产出物审核与执行前审批链路的后端命令随 W3 阶段卡接入；在此之前本页不展示占位条目，也不伪造审核状态。"
      />
      <EmptyState
        title="暂无待审核内容"
        description="文案 / 分镜的 AI 修改建议、产出物接受或部分接受，将在审核链路接入后集中展示。"
      />
    </div>
  );
}

// ---------------------------------------------------------------------------
// 脚本与分镜中心页面
// ---------------------------------------------------------------------------

/**
 * 脚本与分镜中心（docs/18 §2.2 `/studio`、§4.1、docs/19 §5.2）。
 * 三页签：全部文案 / 分镜 / 待审核；点击条目定位到项目工作台对应阶段与版本，本页不重复提供编辑器。
 */
export function StudioCenterPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const tab = normalizeTab(searchParams.get("tab"));

  const projectQuery = useIpcQuery(STUDIO_KEYS.projectOptions, fetchProjectOptions);
  const projects = projectQuery.data?.items ?? [];
  const projectNames = useMemo(
    () => projectNameMap(projectQuery.data?.items ?? []),
    [projectQuery.data],
  );

  const switchTab = (next: string) => {
    setSearchParams((prev) => {
      const nextParams = new URLSearchParams(prev);
      nextParams.set("tab", next);
      return nextParams;
    });
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold text-foreground">脚本与分镜</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          跨项目集中浏览文案、分镜与待审核内容；点击条目进入项目工作台对应阶段与版本，本页面不取代项目详情页。
        </p>
      </header>

      <Tabs items={TAB_ITEMS} value={tab} onChange={switchTab} aria-label="脚本与分镜中心页签" />

      <div className="flex-1 overflow-y-auto">
        {tab === "scripts" ? <ScriptsPanel projects={projects} projectNames={projectNames} /> : null}
        {tab === "storyboards" ? <StoryboardsPanel projects={projects} projectNames={projectNames} /> : null}
        {tab === "pending" ? <PendingPanel /> : null}
      </div>
    </section>
  );
}
