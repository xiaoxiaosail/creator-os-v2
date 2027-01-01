import { cn } from "../../lib/cn";
import { isNullValue, NULL_DISPLAY } from "../internal/null";

export interface TimeTextProps {
  date: string | number | Date | null | undefined;
  className?: string;
  /** 固定展示绝对时间，不做相对换算。 */
  absolute?: boolean;
}

function toDate(value: string | number | Date): Date | null {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? null : date;
}

function formatAbsolute(date: Date): string {
  return date.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function formatRelative(date: Date): string {
  const diff = Date.now() - date.getTime();
  if (diff < 0) return formatAbsolute(date);
  const minutes = Math.floor(diff / 60000);
  if (minutes < 1) return "刚刚";
  if (minutes < 60) return `${minutes} 分钟前`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} 小时前`;
  const days = Math.floor(hours / 24);
  if (days < 30) return `${days} 天前`;
  return formatAbsolute(date);
}

/** 相对时间 + hover 绝对时间（docs/20 §3.1 TimeText）；空值显示 —。 */
export function TimeText({ date, absolute = false, className }: TimeTextProps) {
  if (isNullValue(date)) {
    return <span className={cn("text-muted-foreground", className)}>{NULL_DISPLAY}</span>;
  }
  const parsed = toDate(date);
  if (!parsed) return <span className={cn("text-muted-foreground", className)}>{NULL_DISPLAY}</span>;

  const text = absolute ? formatAbsolute(parsed) : formatRelative(parsed);
  return (
    <span title={formatAbsolute(parsed)} className={cn("text-sm text-foreground", className)}>
      {text}
    </span>
  );
}
