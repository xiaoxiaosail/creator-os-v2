import type { ReactNode } from "react";
import { cn } from "../../lib/cn";
import { Skeleton } from "../skeleton/Skeleton";
import { EmptyState } from "../empty-state/EmptyState";

export interface TableColumn<T> {
  key: string;
  title: ReactNode;
  align?: "left" | "center" | "right";
  width?: string;
  render?: (row: T, index: number) => ReactNode;
}

export interface TableProps<T> {
  columns: TableColumn<T>[];
  data: T[];
  rowKey: (row: T) => string;
  loading?: boolean;
  /** 空状态自定义内容；默认通用空状态。 */
  empty?: ReactNode;
  rowActions?: (row: T) => ReactNode;
  onRowClick?: (row: T) => void;
  className?: string;
}

const alignClasses = {
  left: "text-left",
  center: "text-center",
  right: "text-right",
};

/** 通用数据表格（docs/20 §2 Table / DataTable）：加载骨架、空状态、行操作；分页由调用方组合 Pagination。 */
export function Table<T>({
  columns,
  data,
  rowKey,
  loading = false,
  empty,
  rowActions,
  onRowClick,
  className,
}: TableProps<T>) {
  const alignOf = (column: TableColumn<T>) => alignClasses[column.align ?? "left"];

  return (
    <div className={cn("overflow-x-auto rounded-md border border-border", className)}>
      <table className="w-full text-sm">
        <thead>
          <tr className="border-b border-border bg-surface-2/50">
            {columns.map((column) => (
              <th
                key={column.key}
                style={{ width: column.width }}
                className={cn("px-3 py-2 text-xs font-medium text-secondary", alignOf(column))}
              >
                {column.title}
              </th>
            ))}
            {rowActions ? <th className="px-3 py-2 text-right text-xs font-medium text-secondary">操作</th> : null}
          </tr>
        </thead>
        <tbody>
          {loading ? (
            Array.from({ length: 5 }).map((_, index) => (
              <tr key={`skeleton-${index}`} className="border-b border-border">
                {columns.map((column) => (
                  <td key={column.key} className="px-3 py-2.5">
                    <Skeleton lines={1} />
                  </td>
                ))}
                {rowActions ? <td className="px-3 py-2.5" /> : null}
              </tr>
            ))
          ) : data.length === 0 ? (
            <tr>
              <td colSpan={columns.length + (rowActions ? 1 : 0)} className="px-3 py-6">
                {empty ?? <EmptyState title="暂无数据" description="当前筛选条件下没有记录，可调整筛选或导入新数据。" />}
              </td>
            </tr>
          ) : (
            data.map((row, index) => (
              <tr
                key={rowKey(row)}
                onClick={onRowClick ? () => onRowClick(row) : undefined}
                className={cn("border-b border-border last:border-b-0", onRowClick && "cursor-pointer hover:bg-surface-2/40")}
              >
                {columns.map((column) => (
                  <td key={column.key} className={cn("px-3 py-2.5 text-foreground", alignOf(column))}>
                    {column.render ? column.render(row, index) : String((row as Record<string, unknown>)[column.key] ?? "—")}
                  </td>
                ))}
                {rowActions ? (
                  <td className="px-3 py-2.5 text-right">{rowActions(row)}</td>
                ) : null}
              </tr>
            ))
          )}
        </tbody>
      </table>
    </div>
  );
}
