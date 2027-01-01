/**
 * 素材中心状态徽标（W5-03、docs/20 §2 Badge、docs/03 §8.2 文件状态）。
 * 状态枚举统一走 asset-data 的展示层映射；未登记状态回退中性并保留原文案，不在页面自造颜色。
 */

import { Badge } from "../../shared/ui";
import {
  availabilityDefinition,
  importStatusDefinition,
  mediaTypeDefinition,
  storageStatusDefinition,
} from "./asset-data";

export function MediaTypeBadge({ code }: { code: string }) {
  const meta = mediaTypeDefinition(code);
  return <Badge variant={meta.variant}>{meta.label}</Badge>;
}

export function StorageStatusBadge({ code }: { code: string }) {
  const meta = storageStatusDefinition(code);
  return (
    <Badge variant={meta.variant} dot>
      {meta.label}
    </Badge>
  );
}

export function ImportStatusBadge({ code }: { code: string }) {
  const meta = importStatusDefinition(code);
  return (
    <Badge variant={meta.variant} dot>
      {meta.label}
    </Badge>
  );
}

export function AvailabilityBadge({ code }: { code: string }) {
  const meta = availabilityDefinition(code);
  return <Badge variant={meta.variant}>{meta.label}</Badge>;
}

export function TagBadge({ name }: { name: string }) {
  return <Badge variant="neutral">{name}</Badge>;
}
