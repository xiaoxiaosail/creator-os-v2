/**
 * 制作版本素材引用徽标（W5-09、docs/03 §4.11、docs/04 附录 E）。
 *
 * 制作版本只落 asset_id；标题 / 可用性按 asset_id 二次拉取素材详情。
 * 素材已删除（assetGet 返回 NOT_FOUND 等错误）显式占位「缺失」，不抛错、不留白。
 */

import { useIpcQuery } from "../../../../shared/hooks";
import { Badge } from "../../../../shared/ui";
import { fetchAssetDetail, assetTitle } from "../../../../features/assets/asset-data";
import { MediaTypeBadge, StorageStatusBadge } from "../../../../features/assets/AssetBadges";

interface ProductionAssetChipProps {
  assetId: string;
}

export function ProductionAssetChip({ assetId }: ProductionAssetChipProps) {
  const assetQuery = useIpcQuery(["assets", "detail", assetId], () => fetchAssetDetail(assetId));

  if (assetQuery.isError) {
    return <Badge variant="danger">缺失</Badge>;
  }

  const asset = assetQuery.data;
  if (assetQuery.isPending || !asset) {
    return <Badge variant="neutral">加载中</Badge>;
  }

  return (
    <span className="inline-flex items-center gap-1">
      <MediaTypeBadge code={asset.media_type} />
      <span className="text-xs text-foreground">{assetTitle(asset)}</span>
      <StorageStatusBadge code={asset.storage_status} />
    </span>
  );
}
