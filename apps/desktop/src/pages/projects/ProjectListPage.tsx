/**
 * 内容项目列表页（W4-05、docs/03 §5.1、docs/05 §6、docs/18 §3.1、docs/19 §3.1）。
 *
 * - 卡片 / 表格 / 看板三视图共享同一数据源；切换视图保留筛选与排序；
 * - 筛选：账号、平台、项目状态、当前阶段；排序：创建 / 更新时间；分页翻页加载；
 * - 加载 / 空 / 错误 / 筛选无结果状态显式呈现，不用 0 或假值填充；
 * - 列表数据经统一 IPC 查询约定取数，不直连 invoke、不访问 SQLite / 文件系统。
 */

import { useState } from "react";
import { Link } from "react-router-dom";
import { Plus, FolderKanban } from "lucide-react";
import {
  EMPTY_FILTERS,
  LIST_PAGE_SIZE,
  PROJECT_KEYS,
  SORT_OPTIONS,
  STAGE_OPTIONS,
  STATUS_OPTIONS,
  accountNameMap,
  fetchActiveAccounts,
  fetchPlatforms,
  fetchProjects,
  platformNameMap,
  type ProjectFilters,
} from "../../features/projects/project-data";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Button,
  EmptyState,
  ErrorState,
  Pagination,
  SegmentedControl,
  Select,
  Skeleton,
  type SegmentedOption,
  type SelectOption,
} from "../../shared/ui";
import { ProjectBoardView } from "./views/ProjectBoardView";
import { ProjectCardGrid } from "./views/ProjectCardGrid";
import { ProjectTableView } from "./views/ProjectTableView";

type ViewMode = "card" | "table" | "board";

const VIEW_OPTIONS: SegmentedOption[] = [
  { value: "card", label: "卡片" },
  { value: "table", label: "表格" },
  { value: "board", label: "看板" },
];

const ORDER_OPTIONS: SegmentedOption[] = [
  { value: "desc", label: "最新优先" },
  { value: "asc", label: "最早优先" },
];

function toSelectOptions(
  options: ReadonlyArray<{ value: string; label: string }>,
): SelectOption[] {
  return options.map(({ value, label }) => ({ value, label }));
}

/** 列表页：筛选栏 + 三视图 + 分页。 */
export function ProjectListPage() {
  const [filters, setFilters] = useState<ProjectFilters>(EMPTY_FILTERS);
  const [page, setPage] = useState(1);
  const [view, setView] = useState<ViewMode>("card");

  const listQuery = useIpcQuery(PROJECT_KEYS.list(filters), () => fetchProjects(filters, page));
  const accountsQuery = useIpcQuery(PROJECT_KEYS.accounts, fetchActiveAccounts);
  const platformsQuery = useIpcQuery(PROJECT_KEYS.platforms, fetchPlatforms);

  const items = listQuery.data?.items ?? [];
  const total = listQuery.data?.total ?? 0;
  const accountNames = accountNameMap(accountsQuery.data?.items ?? []);
  const platformNames = platformNameMap(platformsQuery.data ?? []);

  const hasActiveFilters =
    filters.accountId || filters.platformId || filters.status || filters.stage;

  const updateFilter = <K extends keyof ProjectFilters>(key: K, value: ProjectFilters[K]) => {
    setFilters((prev) => ({ ...prev, [key]: value }));
    setPage(1);
  };

  const clearFilters = () => {
    setFilters(EMPTY_FILTERS);
    setPage(1);
  };

  const accountOptions: SelectOption[] = (accountsQuery.data?.items ?? []).map((account) => ({
    value: account.id,
    label: account.name,
  }));
  const platformOptions: SelectOption[] = (platformsQuery.data ?? []).map((platform) => ({
    value: platform.id,
    label: platform.platform_name,
  }));

  return (
    <div className="flex flex-col gap-4 p-4">
      <div className="flex items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-medium text-foreground">内容项目</h1>
          <p className="text-xs text-muted-foreground">管理全部内容项目，按账号、平台、状态与阶段筛选。</p>
        </div>
        <Button asChild size="sm">
          <Link to="/projects/new" aria-label="新建内容项目">
            <Plus className="h-4 w-4" aria-hidden="true" />
            新建项目
          </Link>
        </Button>
      </div>

      <div className="flex flex-wrap items-center gap-2" aria-label="项目筛选">
        <Select
          aria-label="按账号筛选"
          className="w-40"
          placeholder="全部账号"
          clearable
          options={accountOptions}
          value={filters.accountId}
          onChange={(value) => updateFilter("accountId", value)}
          loading={accountsQuery.isPending}
        />
        <Select
          aria-label="按平台筛选"
          className="w-40"
          placeholder="全部平台"
          clearable
          options={platformOptions}
          value={filters.platformId}
          onChange={(value) => updateFilter("platformId", value)}
          loading={platformsQuery.isPending}
        />
        <Select
          aria-label="按项目状态筛选"
          className="w-40"
          placeholder="全部状态"
          clearable
          options={toSelectOptions(STATUS_OPTIONS)}
          value={filters.status}
          onChange={(value) => updateFilter("status", value)}
        />
        <Select
          aria-label="按当前阶段筛选"
          className="w-40"
          placeholder="全部阶段"
          clearable
          options={toSelectOptions(STAGE_OPTIONS)}
          value={filters.stage}
          onChange={(value) => updateFilter("stage", value)}
        />
        <Select
          aria-label="排序字段"
          className="w-36"
          options={toSelectOptions(SORT_OPTIONS)}
          value={filters.sortBy}
          onChange={(value) => updateFilter("sortBy", (value as ProjectFilters["sortBy"]) ?? "created_at")}
        />
        <SegmentedControl
          aria-label="排序方向"
          options={ORDER_OPTIONS}
          value={filters.sortOrder}
          onChange={(value) => updateFilter("sortOrder", (value as ProjectFilters["sortOrder"]) ?? "desc")}
        />
        <SegmentedControl
          aria-label="视图切换"
          options={VIEW_OPTIONS}
          value={view}
          onChange={(value) => setView(value as ViewMode)}
          className="ml-auto"
        />
      </div>

      {listQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="项目列表加载中">
          <Skeleton variant="block" className="h-24" />
          <Skeleton variant="block" className="h-24" />
          <Skeleton variant="block" className="h-24" />
        </div>
      ) : listQuery.error ? (
        <ErrorState
          message={describeError(listQuery.error)}
          code={listQuery.error.code}
          hint="项目列表暂时无法加载，请稍后重试。"
          retryable={isRetryableError(listQuery.error)}
          onRetry={() => void listQuery.refetch()}
        />
      ) : items.length === 0 ? (
        <EmptyState
          icon={<FolderKanban className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
          title={hasActiveFilters ? "没有匹配的项目" : "还没有内容项目"}
          description={
            hasActiveFilters
              ? "当前筛选条件下没有项目，可调整筛选条件或清除全部筛选。"
              : "创建第一个内容项目后，这里会展示项目卡片、当前阶段与最近更新。"
          }
          action={
            hasActiveFilters ? (
              <Button variant="secondary" size="sm" onClick={clearFilters}>
                清除全部筛选
              </Button>
            ) : (
              <Link to="/projects/new" className="text-sm text-primary hover:underline">
                新建内容项目
              </Link>
            )
          }
        />
      ) : (
        <>
          {view === "card" ? (
            <ProjectCardGrid items={items} accountNames={accountNames} platformNames={platformNames} />
          ) : view === "table" ? (
            <ProjectTableView items={items} accountNames={accountNames} platformNames={platformNames} />
          ) : (
            <ProjectBoardView items={items} accountNames={accountNames} platformNames={platformNames} />
          )}
          <div className="flex justify-end">
            <Pagination
              page={page}
              pageSize={LIST_PAGE_SIZE}
              total={total}
              onPageChange={setPage}
            />
          </div>
        </>
      )}
    </div>
  );
}

