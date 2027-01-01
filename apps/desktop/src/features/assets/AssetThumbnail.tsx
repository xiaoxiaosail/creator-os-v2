/**
 * 素材缩略图占位（W5-03、docs/03 §8.3 文件预览、docs/19 §4.2 网格缩略图）。
 *
 * 后端当前未返回可直接渲染的图片 / 视频 / 音频预览地址（无预览 URL 命令，见反馈偏离项）；
 * 本组件按媒体类型渲染类型图标占位，缺失 / 离线素材灰态展示，不伪造预览图、不使用占位外链。
 */

import { File, FileCode, FileSpreadsheet, FileText, Film, Globe, Image, Music, type LucideIcon } from "lucide-react";
import { cn } from "../../shared/lib/cn";
import { fallbackText } from "./asset-data";

const TYPE_ICON: Readonly<Record<string, LucideIcon>> = {
  image: Image,
  video: Film,
  audio: Music,
  pdf: FileText,
  word: FileText,
  excel: FileSpreadsheet,
  text: FileCode,
  webpage: Globe,
  other: File,
};

interface AssetThumbnailProps {
  mediaType: string;
  storageStatus: string;
  /** 画面尺寸（图片等），仅用于角标展示，缺失不渲染。 */
  width?: number | null;
  height?: number | null;
  /** 时长（视频 / 音频，毫秒），仅用于角标展示，缺失不渲染。 */
  durationMs?: number | null;
  size?: "sm" | "md";
  className?: string;
}

/** 缺失 / 离线素材灰态（docs/03 §8.4 存储异常、docs/19 §4.2 缺失项灰态）。 */
function isUnavailable(status: string): boolean {
  return status === "offline" || status === "path_invalid";
}

export function AssetThumbnail({
  mediaType,
  storageStatus,
  width,
  height,
  durationMs,
  size = "md",
  className,
}: AssetThumbnailProps) {
  const Icon = TYPE_ICON[mediaType] ?? File;
  const unavailable = isUnavailable(storageStatus);
  const iconSize = size === "sm" ? "h-6 w-6" : "h-9 w-9";

  return (
    <div
      className={cn(
        "relative flex items-center justify-center overflow-hidden rounded-md border border-border bg-surface-2/60",
        size === "sm" ? "h-16" : "h-28",
        unavailable && "opacity-40 grayscale",
        className,
      )}
      aria-hidden="true"
    >
      <Icon className={cn(iconSize, "text-muted-foreground")} />
      {(width != null && height != null) || durationMs != null ? (
        <span className="absolute bottom-1 right-1 rounded-sm bg-background/80 px-1 py-0.5 text-[10px] text-muted-foreground">
          {durationMs != null ? `${Math.round(durationMs / 1000)}s` : fallbackText(`${width}×${height}`)}
        </span>
      ) : null}
    </div>
  );
}
