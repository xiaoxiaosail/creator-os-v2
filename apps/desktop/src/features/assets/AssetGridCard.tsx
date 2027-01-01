/**
 * 素材网格卡片（W5-03、docs/19 §4.2 网格：缩略图 + 文件名 + 类型角标 + 状态角标）。
 * 选择态用于 AssetPicker 多选；非选择态点击进入详情抽屉。
 */

import { Card } from "../../shared/ui";
import type { AssetDto } from "./asset-data";
import { assetTitle, dimensionLabel, fallbackText, formatFileSize, formatDurationMs } from "./asset-data";
import { MediaTypeBadge, StorageStatusBadge } from "./AssetBadges";
import { AssetThumbnail } from "./AssetThumbnail";

interface AssetGridCardProps {
  asset: AssetDto;
  selected?: boolean;
  selectable?: boolean;
  onOpen?: (asset: AssetDto) => void;
  onToggleSelect?: (asset: AssetDto) => void;
}

export function AssetGridCard({ asset, selected = false, selectable = false, onOpen, onToggleSelect }: AssetGridCardProps) {
  const handleClick = () => {
    if (selectable) {
      onToggleSelect?.(asset);
    } else {
      onOpen?.(asset);
    }
  };

  return (
    <Card
      interactive
      selected={selected}
      onClick={handleClick}
      className="gap-2 p-3"
      role="button"
      tabIndex={0}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          handleClick();
        }
      }}
    >
      <AssetThumbnail
        mediaType={asset.media_type}
        storageStatus={asset.storage_status}
        width={asset.width}
        height={asset.height}
        durationMs={asset.duration_ms}
      />
      <div className="flex flex-col gap-1">
        <span className="truncate text-sm font-medium text-foreground" title={assetTitle(asset)}>
          {assetTitle(asset)}
        </span>
        <span className="truncate text-xs text-muted-foreground">
          {formatFileSize(asset.file_size)}
          {asset.duration_ms != null ? ` · ${formatDurationMs(asset.duration_ms)}` : ""}
          {asset.media_type === "image" ? ` · ${dimensionLabel(asset)}` : ""}
        </span>
        <div className="flex flex-wrap items-center gap-1.5">
          <MediaTypeBadge code={asset.media_type} />
          <StorageStatusBadge code={asset.storage_status} />
          {asset.file_extension ? <span className="text-xs text-muted-foreground">{fallbackText(asset.file_extension)}</span> : null}
        </div>
      </div>
    </Card>
  );
}
