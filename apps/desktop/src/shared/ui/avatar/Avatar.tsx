import { useState } from "react";
import { cn } from "../../lib/cn";

export interface AvatarProps {
  src?: string | null;
  /** 图片加载失败或无 src 时展示的首字母 / 缩写。 */
  fallback: string;
  size?: "sm" | "md" | "lg";
  className?: string;
  alt?: string;
}

const sizeClasses = {
  sm: "h-7 w-7 text-xs",
  md: "h-9 w-9 text-sm",
  lg: "h-11 w-11 text-base",
};

/** 账号 / 用户头像（docs/20 §2 Avatar）：图片失败回退首字母。 */
export function Avatar({ src, fallback, size = "md", className, alt }: AvatarProps) {
  const [failed, setFailed] = useState(false);
  const showImage = Boolean(src) && !failed;

  return (
    <span
      className={cn(
        "inline-flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-surface-2 font-medium text-secondary",
        sizeClasses[size],
        className,
      )}
    >
      {showImage ? (
        <img
          src={src ?? undefined}
          alt={alt ?? fallback}
          className="h-full w-full object-cover"
          onError={() => setFailed(true)}
        />
      ) : (
        <span aria-hidden="true">{fallback.slice(0, 2).toUpperCase()}</span>
      )}
    </span>
  );
}
