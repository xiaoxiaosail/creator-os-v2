import { ChevronLeft, ChevronRight } from "lucide-react";
import { cn } from "../../lib/cn";

export interface PaginationProps {
  page: number;
  pageSize: number;
  total: number;
  onPageChange: (page: number) => void;
  className?: string;
}

function pageNumbers(page: number, count: number): Array<number | "ellipsis"> {
  if (count <= 7) return Array.from({ length: count }, (_, i) => i + 1);
  const candidates = [1, 2, page - 1, page, page + 1, count - 1, count].filter((n) => n >= 1 && n <= count);
  const sorted = Array.from(new Set(candidates)).sort((a, b) => a - b);
  const out: Array<number | "ellipsis"> = [];
  sorted.forEach((n, index) => {
    if (index > 0 && n - sorted[index - 1] > 1) out.push("ellipsis");
    out.push(n);
  });
  return out;
}

/** 分页（docs/20 §2 Pagination，与 PageResult 对齐）。 */
export function Pagination({ page, pageSize, total, onPageChange, className }: PaginationProps) {
  const pageCount = Math.max(1, Math.ceil(total / pageSize));
  const current = Math.min(Math.max(1, page), pageCount);
  const numbers = pageNumbers(current, pageCount);

  const navButton =
    "inline-flex h-8 w-8 items-center justify-center rounded-md text-secondary hover:bg-surface-2 disabled:pointer-events-none disabled:opacity-50";

  return (
    <nav aria-label="分页" className={cn("flex items-center gap-1", className)}>
      <button type="button" aria-label="上一页" disabled={current <= 1} onClick={() => onPageChange(current - 1)} className={navButton}>
        <ChevronLeft className="h-4 w-4" aria-hidden="true" />
      </button>
      {numbers.map((item, index) =>
        item === "ellipsis" ? (
          <span key={`ellipsis-${index}`} className="px-1 text-muted-foreground">
            …
          </span>
        ) : (
          <button
            key={item}
            type="button"
            aria-current={item === current ? "page" : undefined}
            onClick={() => onPageChange(item)}
            className={cn(
              "inline-flex h-8 min-w-8 items-center justify-center rounded-md px-2 text-sm",
              item === current ? "bg-primary-soft text-primary" : "text-secondary hover:bg-surface-2",
            )}
          >
            {item}
          </button>
        ),
      )}
      <button
        type="button"
        aria-label="下一页"
        disabled={current >= pageCount}
        onClick={() => onPageChange(current + 1)}
        className={navButton}
      >
        <ChevronRight className="h-4 w-4" aria-hidden="true" />
      </button>
      <span className="ml-2 text-xs text-muted-foreground">共 {total} 条</span>
    </nav>
  );
}
