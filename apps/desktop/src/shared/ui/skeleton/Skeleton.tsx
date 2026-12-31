import { cn } from "../../lib/cn";

export interface SkeletonProps {
  variant?: "text" | "block" | "circle";
  lines?: number;
  className?: string;
}

/**
 * 骨架屏（docs/20 §2 Skeleton、docs/05 §10.3）：请求超过 300ms 才展示，
 * 组件本身不做延时判断，延时由调用方按状态接入。
 */
export function Skeleton({ variant = "text", lines = 1, className }: SkeletonProps) {
  if (variant === "circle") {
    return <div className={cn("h-10 w-10 rounded-full bg-surface-2", className)} aria-hidden="true" />;
  }
  if (variant === "block") {
    return <div className={cn("h-24 rounded-md bg-surface-2", className)} aria-hidden="true" />;
  }
  return (
    <div className="flex flex-col gap-2" aria-hidden="true">
      {Array.from({ length: lines }).map((_, index) => (
        <div
          key={index}
          className={cn("h-4 rounded-sm bg-surface-2", index === lines - 1 && lines > 1 ? "w-2/3" : "w-full", className)}
        />
      ))}
    </div>
  );
}
