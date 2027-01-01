import { useMemo, useState } from "react";
import { useLocation, useParams, useSearchParams } from "react-router-dom";
import { Lightbulb, Plus, Search } from "lucide-react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Button,
  EmptyState,
  ErrorState,
  Input,
  Pagination,
  Select,
  Table,
  Tabs,
  TimeText,
} from "../../shared/ui";
import {
  fetchInspirations,
  fetchTopics,
  inspirationMatchesQuery,
  topicMatchesQuery,
  TOPIC_KEYS,
  TOPIC_PAGE_SIZE,
  TOPIC_STATUS_META,
  type InspirationDto,
  type TopicDto,
} from "../../features/topics/topic-data";
import { PriorityBadge, TagBadge, TopicStatusBadge } from "../../features/topics/TopicBadges";
import { TopicFormDrawer, type TopicFormState } from "../../features/topics/TopicFormDrawer";
import { TopicDetailDrawer } from "../../features/topics/TopicDetailDrawer";
import { ConvertTopicDialog } from "../../features/topics/ConvertTopicDialog";
import { InspirationFormDrawer } from "../../features/topics/InspirationFormDrawer";
import { InspirationDetailDrawer } from "../../features/topics/InspirationDetailDrawer";
import { ConvertInspirationDialog } from "../../features/topics/ConvertInspirationDialog";

type TabId = "topics" | "inspirations" | "calendar";

const TAB_ITEMS: Array<{ id: TabId; label: string }> = [
  { id: "topics", label: "选题" },
  { id: "inspirations", label: "灵感" },
  { id: "calendar", label: "选题日历" },
];

const STATUS_OPTIONS = Object.entries(TOPIC_STATUS_META).map(([value, meta]) => ({
  value,
  label: meta.label,
}));

const PRIORITY_OPTIONS = [
  { value: "high", label: "高" },
  { value: "medium", label: "中" },
  { value: "low", label: "低" },
];

function normalizeTab(value: string | null): TabId {
  if (value === "inspirations" || value === "calendar") return value;
  return "topics";
}

interface TopicsPanelProps {
  onDetail: (topic: TopicDto) => void;
  onConvert: (topic: TopicDto) => void;
  onCreate: () => void;
}

function TopicsPanel({ onDetail, onConvert, onCreate }: TopicsPanelProps) {
  const [statusFilter, setStatusFilter] = useState<string | null>(null);
  const [priorityFilter, setPriorityFilter] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(1);

  const query = useIpcQuery(
    TOPIC_KEYS.topics({ topic_status: statusFilter, priority: priorityFilter, page }),
    () =>
      fetchTopics({
        topic_status: statusFilter,
        priority: priorityFilter,
        content_type: null,
        page,
        page_size: TOPIC_PAGE_SIZE,
        sort_by: null,
        sort_order: null,
      }),
  );

  const items = useMemo(
    () => (query.data?.items ?? []).filter((topic) => topicMatchesQuery(topic, search)),
    [query.data, search],
  );

  const setStatus = (next: string | null) => {
    setStatusFilter(next);
    setPage(1);
  };
  const setPriority = (next: string | null) => {
    setPriorityFilter(next);
    setPage(1);
  };

  const hasActiveFilter = Boolean(statusFilter || priorityFilter || search.trim());

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={STATUS_OPTIONS}
          value={statusFilter}
          onChange={setStatus}
          clearable
          placeholder="全部状态"
          aria-label="按状态筛选"
          className="w-36"
        />
        <Select
          options={PRIORITY_OPTIONS}
          value={priorityFilter}
          onChange={setPriority}
          clearable
          placeholder="全部优先级"
          aria-label="按优先级筛选"
          className="w-36"
        />
        <Input
          value={search}
          onChange={(event) => {
            setSearch(event.target.value);
            setPage(1);
          }}
          placeholder="在当前页搜索标题 / 观点"
          prefix={<Search className="h-3.5 w-3.5 text-muted-foreground" aria-hidden="true" />}
          aria-label="选题搜索"
          className="w-64"
        />
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="选题列表加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<TopicDto>
          columns={[
            { key: "title", title: "标题", render: (topic) => <span className="font-medium">{topic.title}</span> },
            { key: "topic_status", title: "状态", render: (topic) => <TopicStatusBadge status={topic.topic_status} /> },
            { key: "priority", title: "优先级", render: (topic) => <PriorityBadge priority={topic.priority} /> },
            { key: "content_type", title: "类型", render: (topic) => <TagBadge label={topic.content_type} /> },
            {
              key: "core_angle",
              title: "核心观点",
              render: (topic) => (
                <span className="line-clamp-2 text-muted-foreground">{topic.core_angle ?? "—"}</span>
              ),
            },
            {
              key: "updated_at",
              title: "更新时间",
              render: (topic) => <TimeText date={topic.updated_at} />,
            },
          ]}
          data={items}
          rowKey={(topic) => topic.id}
          loading={query.isPending}
          onRowClick={onDetail}
          rowActions={(topic) => (
            <div className="flex items-center justify-end gap-1">
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={(event) => {
                  event.stopPropagation();
                  onDetail(topic);
                }}
              >
                详情
              </Button>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={(event) => {
                  event.stopPropagation();
                  onConvert(topic);
                }}
              >
                转项目
              </Button>
            </div>
          )}
          empty={
            <EmptyState
              title={hasActiveFilter ? "没有匹配的选题" : "暂无选题"}
              description={
                hasActiveFilter
                  ? "当前筛选或搜索条件下没有选题，可调整条件后重试。"
                  : "当前筛选条件下没有选题，可新建选题或由灵感转换。"
              }
              action={
                <Button type="button" size="sm" onClick={onCreate}>
                  新建选题
                </Button>
              }
            />
          }
        />
      )}

      {query.data && query.data.total > 0 ? (
        <Pagination
          page={query.data.page}
          pageSize={query.data.page_size}
          total={query.data.total}
          onPageChange={setPage}
        />
      ) : null}
    </div>
  );
}

interface InspirationsPanelProps {
  onDetail: (item: InspirationDto) => void;
  onConvert: (item: InspirationDto) => void;
  onCreate: () => void;
}

function InspirationsPanel({ onDetail, onConvert, onCreate }: InspirationsPanelProps) {
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(1);

  const query = useIpcQuery(
    TOPIC_KEYS.inspirations({ page }),
    () =>
      fetchInspirations({
        source_type: null,
        page,
        page_size: TOPIC_PAGE_SIZE,
        sort_by: null,
        sort_order: null,
      }),
  );

  const items = useMemo(
    () => (query.data?.items ?? []).filter((item) => inspirationMatchesQuery(item, search)),
    [query.data, search],
  );
  const hasActiveSearch = Boolean(search.trim());

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Input
          value={search}
          onChange={(event) => {
            setSearch(event.target.value);
            setPage(1);
          }}
          placeholder="在当前页搜索标题 / 内容 / 来源"
          prefix={<Search className="h-3.5 w-3.5 text-muted-foreground" aria-hidden="true" />}
          aria-label="灵感搜索"
          className="w-64"
        />
      </div>

      {query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="灵感列表加载失败，可重试；若持续失败请检查数据库连接。"
        />
      ) : (
        <Table<InspirationDto>
          columns={[
            { key: "title", title: "标题", render: (item) => <span className="font-medium">{item.title}</span> },
            { key: "source_type", title: "来源", render: (item) => <TagBadge label={item.source_type} /> },
            {
              key: "content",
              title: "内容",
              render: (item) => (
                <span className="line-clamp-2 text-muted-foreground">{item.content ?? "—"}</span>
              ),
            },
            {
              key: "captured_at",
              title: "采集时间",
              render: (item) => <TimeText date={item.captured_at} />,
            },
            {
              key: "created_at",
              title: "创建时间",
              render: (item) => <TimeText date={item.created_at} />,
            },
          ]}
          data={items}
          rowKey={(item) => item.id}
          loading={query.isPending}
          onRowClick={onDetail}
          rowActions={(item) => (
            <div className="flex items-center justify-end gap-1">
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={(event) => {
                  event.stopPropagation();
                  onDetail(item);
                }}
              >
                详情
              </Button>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={(event) => {
                  event.stopPropagation();
                  onConvert(item);
                }}
              >
                转选题
              </Button>
            </div>
          )}
          empty={
            <EmptyState
              title={hasActiveSearch ? "没有匹配的灵感" : "暂无灵感"}
              description={
                hasActiveSearch
                  ? "当前搜索条件下没有灵感，可调整关键词后重试。"
                  : "记录临时选题线索，后续可转为选题；原始灵感不会被覆盖。"
              }
              action={
                <Button type="button" size="sm" onClick={onCreate}>
                  记录灵感
                </Button>
              }
            />
          }
        />
      )}

      {query.data && query.data.total > 0 ? (
        <Pagination
          page={query.data.page}
          pageSize={query.data.page_size}
          total={query.data.total}
          onPageChange={setPage}
        />
      ) : null}
    </div>
  );
}

/** 选题日历占位：月视图依赖计划发布日期字段与对应命令，当前后端未提供，不伪造日历数据。 */
function CalendarPanel() {
  return (
    <EmptyState
      icon={<Lightbulb className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
      title="选题日历暂不可用"
      description="日历月视图按计划发布日期展示选题；当前选题记录未提供计划发布日期字段与对应命令，待后端接入后再展示月视图。"
    />
  );
}

/**
 * 选题中心页面（docs/18 §2.2 `/topics`、docs/19 §4.1、docs/02 CREA-001/002）。
 * 三页签：选题 / 灵感 / 选题日历；创建、编辑、详情、转选题、转项目经抽屉与对话框完成。
 */
export function TopicCenterPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const location = useLocation();
  const params = useParams<{ topicId?: string }>();
  const tab = normalizeTab(searchParams.get("tab"));
  const routeTopicId = params.topicId ?? null;

  const [topicDetailId, setTopicDetailId] = useState<string | null>(routeTopicId);
  const [topicForm, setTopicForm] = useState<TopicFormState | null>(() =>
    location.pathname === "/topics/new" || searchParams.get("new") === "topic"
      ? { mode: "create" }
      : null,
  );
  const [convertTopic, setConvertTopic] = useState<TopicDto | null>(null);
  const [inspirationDetailId, setInspirationDetailId] = useState<string | null>(null);
  const [inspirationFormOpen, setInspirationFormOpen] = useState(false);
  const [convertInspiration, setConvertInspiration] = useState<InspirationDto | null>(null);

  const switchTab = (next: string) => {
    setSearchParams((prev) => {
      const params = new URLSearchParams(prev);
      params.set("tab", next);
      return params;
    });
  };

  const openTopicEdit = (topic: TopicDto) => {
    setTopicDetailId(null);
    setTopicForm({ mode: "edit", topic });
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-2xl font-semibold text-foreground">选题中心</h1>
          <p className="max-w-3xl text-sm text-muted-foreground">
            收集灵感线索、沉淀选题并推进到内容项目；原始灵感与选题记录在转换后保留。
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button type="button" variant="secondary" onClick={() => setInspirationFormOpen(true)}>
            <Lightbulb className="h-4 w-4" aria-hidden="true" />
            记录灵感
          </Button>
          <Button type="button" onClick={() => setTopicForm({ mode: "create" })}>
            <Plus className="h-4 w-4" aria-hidden="true" />
            新建选题
          </Button>
        </div>
      </header>

      <Tabs items={TAB_ITEMS} value={tab} onChange={switchTab} aria-label="选题中心页签" />

      <div className="flex-1 overflow-y-auto">
        {tab === "topics" ? (
          <TopicsPanel
            onDetail={(topic) => setTopicDetailId(topic.id)}
            onConvert={(topic) => setConvertTopic(topic)}
            onCreate={() => setTopicForm({ mode: "create" })}
          />
        ) : null}
        {tab === "inspirations" ? (
          <InspirationsPanel
            onDetail={(item) => setInspirationDetailId(item.id)}
            onConvert={(item) => setConvertInspiration(item)}
            onCreate={() => setInspirationFormOpen(true)}
          />
        ) : null}
        {tab === "calendar" ? <CalendarPanel /> : null}
      </div>

      <TopicFormDrawer
        key={topicForm && topicForm.mode === "edit" ? topicForm.topic.id : "topic-create"}
        form={topicForm}
        onClose={() => setTopicForm(null)}
      />
      <TopicDetailDrawer
        topicId={topicDetailId}
        onClose={() => setTopicDetailId(null)}
        onEdit={openTopicEdit}
        onConvert={(topic) => setConvertTopic(topic)}
      />
      <ConvertTopicDialog key={convertTopic?.id ?? "topic-convert-none"} topic={convertTopic} onClose={() => setConvertTopic(null)} />

      <InspirationFormDrawer
        key={inspirationFormOpen ? "inspiration-open" : "inspiration-closed"}
        open={inspirationFormOpen}
        onClose={() => setInspirationFormOpen(false)}
      />
      <InspirationDetailDrawer
        inspirationId={inspirationDetailId}
        onClose={() => setInspirationDetailId(null)}
        onConvert={(item) => setConvertInspiration(item)}
      />
      <ConvertInspirationDialog
        key={convertInspiration?.id ?? "inspiration-convert-none"}
        inspiration={convertInspiration}
        onClose={() => setConvertInspiration(null)}
      />
    </section>
  );
}
