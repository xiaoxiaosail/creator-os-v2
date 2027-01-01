/**
 * 素材详情抽屉（W5-03、docs/18 `/assets/:assetId`、docs/19 §4.2 右侧详情抽屉：
 * 预览、元数据、标签、来源、位置与校验、引用计数；docs/05 §9.3/§9.4）。
 *
 * 数据经统一 IPC 查询；归档 / 校验 / 重定位走变更命令并失效对应缓存；不伪造元数据，缺失字段展示 —。
 */

import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Button,
  Dialog,
  Drawer,
  ErrorState,
  HelpText,
  Input,
  Select,
  Skeleton,
  TimeText,
} from "../../shared/ui";
import { commands, type AssetLocationDto, type RelocateLocationPayload_Deserialize } from "../../ipc/bindings";
import {
  ASSET_INVALIDATION_PREFIXES,
  ASSET_KEYS,
  assetTitle,
  dimensionLabel,
  fallbackText,
  fetchAssetDetail,
  fetchAssetLocations,
  fetchAssetReferences,
  fetchStorageRoots,
  formatDurationMs,
  formatFileSize,
  storageRootNameMap,
} from "./asset-data";
import { AvailabilityBadge, MediaTypeBadge, StorageStatusBadge, TagBadge } from "./AssetBadges";
import { AssetThumbnail } from "./AssetThumbnail";

interface AssetDetailDrawerProps {
  assetId: string | null;
  onClose: () => void;
}

function DefinitionItem({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="text-sm text-foreground">{children}</dd>
    </div>
  );
}

interface RelocateState {
  locationId: string;
  rootId: string | null;
  relativePath: string;
}

/** 素材详情抽屉：打开后按 id 拉取详情、物理位置、引用计数与存储根字典。 */
export function AssetDetailDrawer({ assetId, onClose }: AssetDetailDrawerProps) {
  const queryClient = useQueryClient();
  const [archiveConfirmOpen, setArchiveConfirmOpen] = useState(false);
  const [relocate, setRelocate] = useState<RelocateState | null>(null);
  const [relocateError, setRelocateError] = useState<string | null>(null);

  const detailQuery = useIpcQuery(
    assetId ? ASSET_KEYS.detail(assetId) : ["assets", "detail", "disabled"],
    () => fetchAssetDetail(assetId ?? ""),
    { enabled: Boolean(assetId) },
  );

  const locationsQuery = useIpcQuery(
    assetId ? ASSET_KEYS.locations(assetId) : ["assets", "locations", "disabled"],
    () => fetchAssetLocations(assetId ?? ""),
    { enabled: Boolean(assetId) },
  );

  const referencesQuery = useIpcQuery(
    assetId ? ASSET_KEYS.references(assetId) : ["assets", "references", "disabled"],
    () => fetchAssetReferences(assetId ?? ""),
    { enabled: Boolean(assetId) },
  );

  const rootsQuery = useIpcQuery(ASSET_KEYS.storageRoots, fetchStorageRoots);

  const archiveMutation = useIpcMutation((id: string) => commands.assetArchive({ id }), {
    invalidate: { queryClient, prefixes: ASSET_INVALIDATION_PREFIXES },
    onSuccess: () => onClose(),
  });

  const verifyMutation = useIpcMutation((locationId: string) => commands.assetVerify({ asset_location_id: locationId }), {
    invalidate: { queryClient, prefixes: ASSET_INVALIDATION_PREFIXES },
  });

  const relocateMutation = useIpcMutation((payload: RelocateLocationPayload_Deserialize) => commands.assetRelocate(payload), {
    invalidate: { queryClient, prefixes: ASSET_INVALIDATION_PREFIXES },
    onSuccess: () => {
      setRelocate(null);
      setRelocateError(null);
    },
  });

  if (!assetId) return null;

  const asset = detailQuery.data;
  const locations = locationsQuery.data ?? [];
  const references = referencesQuery.data;
  const rootNames = storageRootNameMap(rootsQuery.data?.items ?? []);

  const submitRelocate = () => {
    if (!relocate) return;
    const relativePath = relocate.relativePath.trim();
    if (!relativePath) {
      setRelocateError("请填写新的相对路径");
      return;
    }
    relocateMutation.mutate({
      asset_location_id: relocate.locationId,
      storage_root_id: relocate.rootId,
      relative_path: relativePath,
    });
  };

  return (
    <Drawer
      open
      onClose={onClose}
      title={asset ? assetTitle(asset) : "素材详情"}
      description={asset ? `${asset.media_type} · ${asset.storage_status}` : undefined}
      width={480}
      footer={
        asset ? (
          <Button
            type="button"
            variant="danger"
            loading={archiveMutation.isPending}
            onClick={() => setArchiveConfirmOpen(true)}
          >
            归档素材
          </Button>
        ) : null
      }
    >
      {detailQuery.isPending ? (
        <Skeleton lines={6} />
      ) : detailQuery.error ? (
        <ErrorState
          message={describeError(detailQuery.error)}
          code={detailQuery.error.code}
          retryable={isRetryableError(detailQuery.error)}
          onRetry={() => void detailQuery.refetch()}
          hint="素材详情加载失败，可重试或返回列表后重新打开。"
        />
      ) : !asset ? (
        <ErrorState message="素材不存在或已被归档" retryable={false} hint="可返回素材中心列表刷新后重试。" />
      ) : (
        <div className="flex flex-col gap-5">
          <AssetThumbnail
            mediaType={asset.media_type}
            storageStatus={asset.storage_status}
            width={asset.width}
            height={asset.height}
            durationMs={asset.duration_ms}
            className="h-36"
          />

          <section className="flex flex-col gap-3">
            <h3 className="text-sm font-medium text-foreground">基础信息</h3>
            <dl className="grid grid-cols-2 gap-3">
              <DefinitionItem label="文件名">{fallbackText(asset.file_name)}</DefinitionItem>
              <DefinitionItem label="原始文件名">{fallbackText(asset.original_file_name)}</DefinitionItem>
              <DefinitionItem label="格式">{fallbackText(asset.file_extension)}</DefinitionItem>
              <DefinitionItem label="MIME">{fallbackText(asset.mime_type)}</DefinitionItem>
              <DefinitionItem label="大小">{formatFileSize(asset.file_size)}</DefinitionItem>
              <DefinitionItem label="尺寸">{dimensionLabel(asset)}</DefinitionItem>
              <DefinitionItem label="时长">{formatDurationMs(asset.duration_ms)}</DefinitionItem>
              <DefinitionItem label="哈希">{fallbackText(asset.sha256)}</DefinitionItem>
              <DefinitionItem label="创建时间">
                <TimeText date={asset.created_at} />
              </DefinitionItem>
              <DefinitionItem label="更新时间">
                <TimeText date={asset.updated_at} />
              </DefinitionItem>
            </dl>
          </section>

          <section className="flex flex-col gap-2">
            <h3 className="text-sm font-medium text-foreground">标签</h3>
            {asset.tags.length > 0 ? (
              <div className="flex flex-wrap gap-1.5">
                {asset.tags.map((tag) => (
                  <TagBadge key={tag.id} name={tag.tag_name} />
                ))}
              </div>
            ) : (
              <p className="text-sm text-muted-foreground">暂无标签</p>
            )}
          </section>

          <section className="flex flex-col gap-2">
            <h3 className="text-sm font-medium text-foreground">物理位置</h3>
            {locationsQuery.isPending ? (
              <Skeleton lines={2} />
            ) : locationsQuery.error ? (
              <p className="text-sm text-danger">位置信息加载失败</p>
            ) : locations.length === 0 ? (
              <p className="text-sm text-muted-foreground">暂无物理位置记录</p>
            ) : (
              <ul className="flex flex-col gap-2">
                {locations.map((location: AssetLocationDto) => (
                  <li key={location.id} className="rounded-md border border-border p-3">
                    <div className="flex items-center justify-between gap-2">
                      <AvailabilityBadge code={location.availability_status} />
                      <span className="text-xs text-muted-foreground">
                        {location.last_checked_at ? <TimeText date={location.last_checked_at} /> : "未校验"}
                      </span>
                    </div>
                    <p className="mt-1 break-all text-sm text-foreground">{location.relative_path}</p>
                    <p className="mt-0.5 text-xs text-muted-foreground">
                      存储根：{fallbackText(rootNames.get(location.storage_root_id))}
                    </p>
                    <div className="mt-2 flex flex-wrap gap-2">
                      <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        loading={verifyMutation.isPending && verifyMutation.variables === location.id}
                        onClick={() => verifyMutation.mutate(location.id)}
                      >
                        校验位置
                      </Button>
                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => {
                          setRelocate({ locationId: location.id, rootId: location.storage_root_id, relativePath: "" });
                          setRelocateError(null);
                        }}
                      >
                        重新定位
                      </Button>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="flex flex-col gap-3">
            <h3 className="text-sm font-medium text-foreground">引用情况</h3>
            <dl className="grid grid-cols-2 gap-3">
              <DefinitionItem label="关联项目">{references ? String(references.project_count) : "—"}</DefinitionItem>
              <DefinitionItem label="关联镜头">{references ? String(references.shot_count) : "—"}</DefinitionItem>
            </dl>
          </section>

          <div className="flex flex-wrap items-center gap-1.5">
            <MediaTypeBadge code={asset.media_type} />
            <StorageStatusBadge code={asset.storage_status} />
          </div>
        </div>
      )}

      <Dialog
        open={archiveConfirmOpen}
        onClose={() => setArchiveConfirmOpen(false)}
        title="归档素材"
        description="归档后素材不在常规列表展示；归档不物理删除，可由后续管理入口恢复。"
        size="sm"
        footer={
          <>
            <Button type="button" variant="secondary" onClick={() => setArchiveConfirmOpen(false)} disabled={archiveMutation.isPending}>
              取消
            </Button>
            <Button
              type="button"
              variant="danger"
              loading={archiveMutation.isPending}
              onClick={() => asset && archiveMutation.mutate(asset.id)}
            >
              确认归档
            </Button>
          </>
        }
      >
        {archiveMutation.error ? <p className="text-sm text-danger">{describeError(archiveMutation.error)}</p> : null}
      </Dialog>

      <Dialog
        open={relocate !== null}
        onClose={() => {
          if (!relocateMutation.isPending) setRelocate(null);
        }}
        title="重新定位素材"
        description="填写素材在存储根下的新相对路径；用于原位置缺失 / 迁移后找回文件。"
        size="sm"
        footer={
          <>
            <Button type="button" variant="secondary" onClick={() => setRelocate(null)} disabled={relocateMutation.isPending}>
              取消
            </Button>
            <Button type="button" loading={relocateMutation.isPending} onClick={submitRelocate}>
              确认重定位
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-3">
          <div className="flex flex-col gap-1">
            <span className="text-xs text-muted-foreground">新相对路径</span>
            <Input
              value={relocate?.relativePath ?? ""}
              onChange={(event) => setRelocate((prev) => (prev ? { ...prev, relativePath: event.target.value } : prev))}
              placeholder="例如：assets/2027/01/clip-001.mp4"
              aria-label="新相对路径"
              error={Boolean(relocateError)}
            />
            <HelpText text={relocateError ?? undefined} error />
          </div>
          <div className="flex flex-col gap-1">
            <span className="text-xs text-muted-foreground">存储根（可选，默认沿用原存储根）</span>
            <Select
              options={(rootsQuery.data?.items ?? []).map((root) => ({ value: root.id, label: root.storage_name }))}
              value={relocate?.rootId ?? null}
              onChange={(next) => setRelocate((prev) => (prev ? { ...prev, rootId: next } : prev))}
              clearable
              placeholder="沿用原存储根"
              aria-label="选择存储根"
            />
          </div>
          {relocateMutation.error ? <p className="text-sm text-danger">{describeError(relocateMutation.error)}</p> : null}
        </div>
      </Dialog>
    </Drawer>
  );
}
