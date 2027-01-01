/**
 * AssetPicker 素材选择器（W5-03、docs/20 §3.2：弹窗式选择器，网格 + 搜索 + 筛选 + 多选，
 * 返回 asset_id 列表；无素材时引导导入）。
 *
 * 供脚本 / 分镜等后续场景关联素材复用；本组件只负责选择与回传 id，不直接写关联命令
 * （关联写入由调用方场景卡完成）。数据经统一 IPC 查询，不伪造条目。
 */

import { useMemo, useState } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Button, Checkbox, Dialog, EmptyState, ErrorState, Input, Select } from "../../shared/ui";
import {
  ASSET_KEYS,
  assetTitle,
  EMPTY_ASSET_FILTERS,
  fetchAssets,
  fetchTags,
  formatFileSize,
  MEDIA_TYPE_OPTIONS,
  type AssetDto,
} from "../../features/assets/asset-data";
import { MediaTypeBadge, StorageStatusBadge } from "../../features/assets/AssetBadges";

export interface AssetPickerProps {
  open: boolean;
  onClose: () => void;
  /** 确认回调：回传选中素材 id 列表（顺序按勾选先后无关，由调用方使用）。 */
  onConfirm: (assetIds: string[]) => void;
  /** 初始已选 id（编辑已有素材关联时回显）。 */
  initialSelected?: string[];
  title?: string;
}

export function AssetPicker({ open, onClose, onConfirm, initialSelected = [], title = "选择素材" }: AssetPickerProps) {
  const [keyword, setKeyword] = useState<string | null>(null);
  const [mediaType, setMediaType] = useState<string | null>(null);
  const [tagId, setTagId] = useState<string | null>(null);
  const [selected, setSelected] = useState<ReadonlySet<string>>(() => new Set(initialSelected));
  const [prevOpen, setPrevOpen] = useState(open);

  // 每次打开时按初始已选回显，避免上次选择残留（React 官方「prop 变化时重置状态」写法）。
  if (open !== prevOpen) {
    setPrevOpen(open);
    if (open) setSelected(new Set(initialSelected));
  }

  const filters = useMemo(
    () => ({ ...EMPTY_ASSET_FILTERS, keyword, mediaType, tagId }),
    [keyword, mediaType, tagId],
  );

  const assetsQuery = useIpcQuery(ASSET_KEYS.list(filters, 1), () => fetchAssets(filters, 1), { enabled: open });
  const tagsQuery = useIpcQuery(ASSET_KEYS.tagOptions, fetchTags, { enabled: open });

  const assets = assetsQuery.data?.items ?? [];
  const tagOptions = (tagsQuery.data ?? []).map((tag) => ({ value: tag.id, label: tag.tag_name }));

  const toggle = (asset: AssetDto) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(asset.id)) {
        next.delete(asset.id);
      } else {
        next.add(asset.id);
      }
      return next;
    });
  };

  const confirm = () => {
    onConfirm(Array.from(selected));
    onClose();
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={title}
      description={`已选 ${selected.size} 项；仅可选择当前素材库中的文件。`}
      size="lg"
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button type="button" disabled={selected.size === 0} onClick={confirm}>
            确认选择（{selected.size}）
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Input
            value={keyword ?? ""}
            onChange={(event) => setKeyword(event.target.value.trim() || null)}
            placeholder="搜索文件名"
            aria-label="搜索素材"
            className="w-48"
          />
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
            options={tagOptions}
            value={tagId}
            onChange={setTagId}
            clearable
            placeholder="全部标签"
            aria-label="按标签筛选"
            className="w-36"
          />
        </div>

        {assetsQuery.error ? (
          <ErrorState
            message={describeError(assetsQuery.error)}
            code={assetsQuery.error.code}
            retryable={isRetryableError(assetsQuery.error)}
            onRetry={() => void assetsQuery.refetch()}
            hint="素材列表加载失败，可重试。"
          />
        ) : assetsQuery.isPending ? (
          <p className="text-sm text-muted-foreground">加载素材…</p>
        ) : assets.length === 0 ? (
          <EmptyState
            title="素材库为空"
            description="当前筛选下没有可选择的素材；请先在素材中心导入文件，再回来选择关联。"
          />
        ) : (
          <ul className="grid grid-cols-2 gap-2">
            {assets.map((asset) => {
              const checked = selected.has(asset.id);
              return (
                <li key={asset.id}>
                  <label
                    className={`flex cursor-pointer items-start gap-2 rounded-md border p-3 ${
                      checked ? "border-primary/50 bg-primary-soft/30" : "border-border"
                    }`}
                  >
                    <Checkbox checked={checked} onChange={() => toggle(asset)} aria-label={`选择 ${assetTitle(asset)}`} />
                    <span className="flex min-w-0 flex-col gap-1">
                      <span className="truncate text-sm font-medium text-foreground">{assetTitle(asset)}</span>
                      <span className="text-xs text-muted-foreground">{formatFileSize(asset.file_size)}</span>
                      <span className="flex flex-wrap gap-1.5">
                        <MediaTypeBadge code={asset.media_type} />
                        <StorageStatusBadge code={asset.storage_status} />
                      </span>
                    </span>
                  </label>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </Dialog>
  );
}
