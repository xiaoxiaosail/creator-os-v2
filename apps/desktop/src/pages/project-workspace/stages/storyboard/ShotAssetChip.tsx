/**
 * 镜头素材引用徽标（W5-08、docs/03 §4.8、docs/19 §3.2.4）。
 *
 * 镜头-素材关联只落 asset_id；标题 / 可用性需按 asset_id 二次拉取素材详情。
 * - 素材已删除（assetGet 返回 NOT_FOUND 等错误）：显式占位「缺失」，不抛错、不留空白；
 * - 素材路径失效（path_invalid）：存储状态徽标显示「缺失」；离线 / 待同步等状态走既有素材状态映射。
 */

import { useIpcQuery } from "../../../../shared/hooks";
import { Badge } from "../../../../shared/ui";
import { fetchAssetDetail, assetTitle } from "../../../../features/assets/asset-data";
import { StorageStatusBadge } from "../../../../features/assets/AssetBadges";
import { usageTypeLabel } from "../../../../features/storyboards/storyboard-data";

interface ShotAssetChipProps {
  assetId: string;
  usageType: string | null | undefined;
}

export function ShotAssetChip({ assetId, usageType }: ShotAssetChipProps) {
  const assetQuery = useIpcQuery(["assets", "detail", assetId], () => fetchAssetDetail(assetId));

  if (assetQuery.isError) {
    return (
      <span className="inline-flex items-center gap-1">
        <Badge variant="danger">缺失</Badge>
        <span className="text-xs text-muted-foreground">{usageTypeLabel(usageType)}</span>
      </span>
    );
  }

  const asset = assetQuery.data;
  if (assetQuery.isPending || !asset) {
    return (
      <span className="inline-flex items-center gap-1">
        <Badge variant="neutral">加载中</Badge>
        <span className="text-xs text-muted-foreground">{usageTypeLabel(usageType)}</span>
      </span>
    );
  }

  return (
    <span className="inline-flex items-center gap-1">
      <StorageStatusBadge code={asset.storage_status} />
      <span className="text-xs text-foreground">{assetTitle(asset)}</span>
      <span className="text-xs text-muted-foreground">{usageTypeLabel(usageType)}</span>
    </span>
  );
}
