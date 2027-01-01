/**
 * 素材中心（W5-03、docs/18 §2.2 `/assets`、§4.1 路由与查询参数、docs/19 §4.2、docs/02 ASSET-001/002）。
 *
 * 网格 / 列表切换、类型 / 状态 / 标签 / 关键词筛选、详情抽屉、导入任务进度与重试 / 取消；
 * 数据全部经统一 IPC 查询，事件命中后失效对应缓存；不伪造素材、进度与预览。
 */

import { useMemo, useState } from "react";
import { useParams, useSearchParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { FolderOpen, Plus, Search } from "lucide-react";
import { describeError, isRetryableError } from "../../shared/api";
import { useEventInvalidation, useIpcQuery } from "../../shared/hooks";
import {
  Banner,
  Button,
  Dialog,
  EmptyState,
  ErrorState,
  Input,
  Pagination,
  SegmentedControl,
  Select,
  Table,
  TimeText,
} from "../../shared/ui";
import {
  ASSET_INVALIDATION_PREFIXES,
  ASSET_KEYS,
  assetTitle,
  EMPTY_ASSET_FILTERS,
  fetchAssets,
  fetchStorageRoots,
  fetchTags,
  formatFileSize,
  MEDIA_TYPE_OPTIONS,
  STORAGE_STATUS_OPTIONS,
  type AssetDto,
  type ViewMode,
} from "../../features/assets/asset-data";
import { MediaTypeBadge, StorageStatusBadge } from "../../features/assets/AssetBadges";
import { AssetGridCard } from "../../features/assets/AssetGridCard";
import { AssetDetailDrawer } from "../../features/assets/AssetDetailDrawer";
import { ImportJobsPanel } from "../../features/assets/ImportJobsPanel";
import { ImportAssetDialog } from "../../features/assets/ImportAssetDialog";

/** docs/18 §4.1 `view=recent|pending|missing`：待处理 / 缺失映射到存储状态过滤。 */
type ViewFilter = "recent" | "pending" | "missing";

function normalizeView(value: string | null): ViewFilter {
  if (value === "pending" || value === "missing") return value;
  return "recent";
}

function viewToStorageStatus(view: ViewFilter): string | null {
  if (view === "pending") return "pending_sync";
  if (view === "missing") return "path_invalid";
  return null;
}

export function AssetCenterPage() {
  const queryClient = useQueryClient();
  const params = useParams<{ assetId?: string }>();
  const [searchParams, setSearchParams] = useSearchParams();

  const initialView = normalizeView(searchParams.get("view"));
  const [keyword, setKeyword] = useState<string | null>(null);
  const [mediaType, setMediaType] = useState<string | null>(searchParams.get("type"));
  const [storageStatus, setStorageStatus] = useState<string | null>(
    viewToStorageStatus(initialView) ?? searchParams.get("status"),
  );
  const [tagId, setTagId] = useState<string | null>(searchParams.get("tag"));
  const [projectId] = useState<string | null>(searchParams.get("projectId"));
  const [viewMode, setViewMode] = useState<ViewMode>("grid");
  const [detailId, setDetailId] = useState<string | null>(params.assetId ?? null);
  const [importOpen, setImportOpen] = useState(false);
  const [jobsOpen, setJobsOpen] = useState(false);
  const [page, setPage] = useState(1);

  const filters = useMemo(
    () => ({ ...EMPTY_ASSET_FILTERS, keyword, mediaType, storageStatus, tagId, projectId }),
    [keyword, mediaType, storageStatus, tagId, projectId],
  );

  const assetsQuery = useIpcQuery(ASSET_KEYS.list(filters, page), () => fetchAssets(filters, page));
  const tagsQuery = useIpcQuery(ASSET_KEYS.tagOptions, fetchTags);
  const rootsQuery = useIpcQuery(ASSET_KEYS.storageRoots, fetchStorageRoots);

  // 事件 → 缓存失效：素材 / 导入任务变更后刷新列表与详情（事件只作失效信号，不写入业务数据）。
  useEventInvalidation(queryClient, {
    "asset.import.completed": ASSET_INVALIDATION_PREFIXES,
    "asset.archive": [["assets"]],
    "asset.update_tags": [["assets"]],
    "asset.verify": [["assets"], ["assets", "detail"]],
    "asset.relocate": [["assets"], ["assets", "detail"]],
    "asset.delete": [["assets"]],
  });

  const tags = tagsQuery.data ?? [];
  const tagOptions = tags.map((tag) => ({ value: tag.id, label: tag.tag_name }));
  const assets = assetsQuery.data?.items ?? [];
  const offlineRoots = (rootsQuery.data?.items ?? []).filter((root) => root.status === "offline");

  const syncParam = (key: string, value: string | null) => {
    setSearchParams((prev) => {
      const next = new URLSearchParams(prev);
      if (value == null) {
        next.delete(key);
      } else {
        next.set(key, value);
      }
      return next;
    });
  };

  const openDetail = (asset: AssetDto) => setDetailId(asset.id);

  const hasFilter = Boolean(keyword || mediaType || storageStatus || tagId);

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold text-foreground">素材中心</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          集中浏览图片、视频、音频与文档素材，查看元数据、物理位置与引用情况；导入与缺失恢复在本页完成。
        </p>
      </header>

      {offlineRoots.length > 0 ? (
        <Banner
          type="warning"
          title="存储根离线"
          description={`${offlineRoots.map((root) => root.storage_name).join("、")} 当前不可用，离线 / 缺失素材已灰态展示；检查存储连接后可在详情中重新校验位置。`}
        />
      ) : null}

      <div className="flex flex-wrap items-center gap-2">
        <Button type="button" size="sm" onClick={() => setImportOpen(true)}>
          <Plus className="h-4 w-4" aria-hidden="true" />
          导入素材
        </Button>
        <Button type="button" size="sm" variant="secondary" onClick={() => setJobsOpen(true)}>
          <FolderOpen className="h-4 w-4" aria-hidden="true" />
          导入任务
        </Button>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <Input
            value={keyword ?? ""}
            onChange={(event) => {
              setKeyword(event.target.value.trim() || null);
              setPage(1);
            }}
            placeholder="搜索文件名"
            aria-label="搜索素材"
            prefix={<Search className="h-4 w-4 text-muted-foreground" aria-hidden="true" />}
            className="w-44"
          />
          <Select
            options={MEDIA_TYPE_OPTIONS}
            value={mediaType}
            onChange={(next) => {
              setMediaType(next);
              setPage(1);
              syncParam("type", next);
            }}
            clearable
            placeholder="全部类型"
            aria-label="按媒体类型筛选"
            className="w-36"
          />
          <Select
            options={STORAGE_STATUS_OPTIONS}
            value={storageStatus}
            onChange={(next) => {
              setStorageStatus(next);
              setPage(1);
              syncParam("status", next);
            }}
            clearable
            placeholder="全部状态"
            aria-label="按状态筛选"
            className="w-36"
          />
          <Select
            options={tagOptions}
            value={tagId}
            onChange={(next) => {
              setTagId(next);
              setPage(1);
              syncParam("tag", next);
            }}
            clearable
            placeholder="全部标签"
            aria-label="按标签筛选"
            className="w-36"
          />
          <SegmentedControl
            options={[
              { value: "grid", label: "网格" },
              { value: "list", label: "列表" },
            ]}
            value={viewMode}
            onChange={(next) => setViewMode(next as ViewMode)}
            aria-label="切换视图模式"
          />
        </div>
      </div>

      <div className="flex-1 overflow-y-auto">
        {assetsQuery.error ? (
          <ErrorState
            message={describeError(assetsQuery.error)}
            code={assetsQuery.error.code}
            retryable={isRetryableError(assetsQuery.error)}
            onRetry={() => void assetsQuery.refetch()}
            hint="素材列表加载失败，可重试；若持续失败请检查数据库与存储连接。"
          />
        ) : assetsQuery.isPending ? (
          <p className="text-sm text-muted-foreground">加载素材…</p>
        ) : assets.length === 0 ? (
          <EmptyState
            title={hasFilter ? "没有匹配的素材" : "暂无素材"}
            description={
              hasFilter
                ? "当前类型 / 状态 / 标签 / 关键词筛选下没有素材，可调整条件后重试。"
                : "从本地导入图片、视频、音频或文档；素材入库后在此统一管理预览、位置与引用。"
            }
            action={
              hasFilter ? undefined : (
                <Button type="button" size="sm" onClick={() => setImportOpen(true)}>
                  导入素材
                </Button>
              )
            }
          />
        ) : viewMode === "grid" ? (
          <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
            {assets.map((asset) => (
              <AssetGridCard key={asset.id} asset={asset} onOpen={openDetail} />
            ))}
          </div>
        ) : (
          <Table<AssetDto>
            columns={[
              { key: "name", title: "名称", render: (asset) => <span className="font-medium">{assetTitle(asset)}</span> },
              { key: "media_type", title: "类型", render: (asset) => <MediaTypeBadge code={asset.media_type} /> },
              { key: "file_size", title: "大小", render: (asset) => formatFileSize(asset.file_size) },
              { key: "storage_status", title: "状态", render: (asset) => <StorageStatusBadge code={asset.storage_status} /> },
              { key: "updated_at", title: "更新时间", render: (asset) => <TimeText date={asset.updated_at} /> },
            ]}
            data={assets}
            rowKey={(asset) => asset.id}
            loading={assetsQuery.isPending}
            onRowClick={openDetail}
            empty={<EmptyState title="暂无素材" description="当前筛选条件下没有素材。" />}
          />
        )}

        {assetsQuery.data && assetsQuery.data.total > 0 ? (
          <div className="mt-3">
            <Pagination
              page={assetsQuery.data.page}
              pageSize={assetsQuery.data.page_size}
              total={assetsQuery.data.total}
              onPageChange={setPage}
            />
          </div>
        ) : null}
      </div>

      <AssetDetailDrawer assetId={detailId} onClose={() => setDetailId(null)} />
      <ImportAssetDialog open={importOpen} onClose={() => setImportOpen(false)} />
      <Dialog
        open={jobsOpen}
        onClose={() => setJobsOpen(false)}
        title="导入任务"
        description="文件导入的进度、失败重试与取消；进度来自后端任务记录。"
        size="lg"
      >
        <ImportJobsPanel />
      </Dialog>
    </section>
  );
}
