/**
 * 项目工作台 · 素材阶段（W5-06、docs/03 §4.5、docs/18 §3.1、docs/19 §4.2）：
 * 展示当前项目已关联素材，按媒体类型 / 存储状态分类；缺失 / 离线素材灰态并提示。
 * 项目素材关联的「添加 / 移除」IPC 命令尚未暴露（见 feedback/W5-06.md 缺口申报），
 * 本页只读展示，不绕过 ipcClient、不伪造条目。
 */
import { useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { describeError, isRetryableError } from "../../../../shared/api";
import { useIpcQuery } from "../../../../shared/hooks";
import { Banner, Button, EmptyState, ErrorState, Select, Skeleton } from "../../../../shared/ui";
import {
  ASSET_KEYS,
  EMPTY_ASSET_FILTERS,
  fetchAssets,
  fetchStorageRoots,
  MEDIA_TYPE_OPTIONS,
  STORAGE_STATUS_OPTIONS,
  type AssetDto,
} from "../../../../features/assets/asset-data";
import { AssetGridCard } from "../../../../features/assets/AssetGridCard";

export function AssetsStagePage() {
  const { projectId } = useParams<{ projectId: string }>();
  const navigate = useNavigate();
  const [mediaType, setMediaType] = useState<string | null>(null);
  const [storageStatus, setStorageStatus] = useState<string | null>(null);

  const filters = { ...EMPTY_ASSET_FILTERS, projectId: projectId ?? null, mediaType, storageStatus };

  const assetsQuery = useIpcQuery(ASSET_KEYS.list(filters, 1), () => fetchAssets(filters, 1));
  const rootsQuery = useIpcQuery(ASSET_KEYS.storageRoots, fetchStorageRoots);

  const assets = assetsQuery.data?.items ?? [];
  const offlineRoots = (rootsQuery.data?.items ?? []).filter((root) => root.status === "offline");
  const hasFilter = mediaType != null || storageStatus != null;

  const openAsset = (asset: AssetDto) => {
    navigate(`/assets/${asset.id}`);
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-xl font-semibold text-foreground">项目素材</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          当前项目已关联的图片、视频、音频与文档素材；离线 / 缺失素材灰态展示，可进入详情重新校验位置。
        </p>
      </header>

      {offlineRoots.length > 0 ? (
        <Banner
          type="warning"
          title="存储根离线"
          description={`${offlineRoots.map((root) => root.storage_name).join("、")} 当前不可用，离线 / 缺失素材已灰态展示。`}
        />
      ) : null}

      <div className="flex flex-wrap items-center gap-2">
        <Select
          options={MEDIA_TYPE_OPTIONS}
          value={mediaType}
          onChange={setMediaType}
          clearable
          placeholder="全部类型"
          aria-label="按媒体类型筛选"
          className="w-36"
        />
        <Select
          options={STORAGE_STATUS_OPTIONS}
          value={storageStatus}
          onChange={setStorageStatus}
          clearable
          placeholder="全部状态"
          aria-label="按存储状态筛选"
          className="w-36"
        />
        <Button type="button" variant="secondary" onClick={() => navigate("/assets")}>
          素材中心
        </Button>
      </div>

      <div className="flex-1 overflow-y-auto">
        {assetsQuery.error ? (
          <ErrorState
            message={describeError(assetsQuery.error)}
            code={assetsQuery.error.code}
            retryable={isRetryableError(assetsQuery.error)}
            onRetry={() => void assetsQuery.refetch()}
            hint="项目素材加载失败，可重试；若持续失败请检查数据库与存储连接。"
          />
        ) : assetsQuery.isPending ? (
          <Skeleton lines={3} className="max-w-md" />
        ) : assets.length === 0 ? (
          <EmptyState
            title={hasFilter ? "没有匹配的素材" : "暂无项目素材"}
            description={
              hasFilter
                ? "当前类型 / 状态筛选下没有素材，可调整条件后重试。"
                : "当前项目尚未关联素材；素材导入与统一管理在素材中心完成。"
            }
            action={
              <Button type="button" size="sm" onClick={() => navigate("/assets")}>
                前往素材中心
              </Button>
            }
          />
        ) : (
          <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
            {assets.map((asset) => (
              <li key={asset.id}>
                <AssetGridCard asset={asset} onOpen={openAsset} />
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
