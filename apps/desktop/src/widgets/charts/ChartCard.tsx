import type { ReactNode } from "react";
import {
  Card,
  EmptyState,
  ErrorState,
  Skeleton,
} from "../../shared/ui";
import { NULL_DISPLAY } from "../../shared/ui/internal/null";

interface ChartErrorState {
  code?: string;
  message: string;
  hint?: string;
  retryable?: boolean;
  onRetry?: () => void;
}

export interface ChartCardProps {
  /** 指标名称（docs/03 §9.5：图表必须标注指标名称）。 */
  title: string;
  /** 时间范围 / 口径说明，展示在标题下方。 */
  subtitle?: string;
  /** 数据来源脚注（docs/03 §9.5：必须标注数据来源与时间范围）。 */
  source?: string;
  /** 加载中：展示骨架屏，不渲染图表。 */
  loading?: boolean;
  /** 加载失败：展示错误态与可重试入口。 */
  error?: ChartErrorState | null;
  /** 数据不足（docs/03 §10.5）：保留可计算部分，同时标注可信度受限。 */
  insufficient?: boolean;
  insufficientNote?: string;
  /** 无数据：展示空状态，不渲染空图表。 */
  empty?: boolean;
  emptyTitle?: string;
  emptyDescription?: string;
  children: ReactNode;
}

/**
 * 图表卡片外壳（docs/20 §2 ChartCard）：统一标题 / 时间范围 / 数据来源脚注，
 * 并封装加载 / 错误 / 空 / 数据不足四态；图表本体由 children 注入。
 */
export function ChartCard({
  title,
  subtitle,
  source,
  loading = false,
  error = null,
  insufficient = false,
  insufficientNote,
  empty = false,
  emptyTitle = "暂无数据",
  emptyDescription = "当前筛选条件下还没有可绘图的数据。",
  children,
}: ChartCardProps) {
  const footer = source ? (
    <p className="text-xs text-muted-foreground">数据来源：{source}</p>
  ) : (
    <p className="text-xs text-muted-foreground">数据来源：{NULL_DISPLAY}</p>
  );

  return (
    <Card
      header={
        <div className="flex flex-col gap-1">
          <h3 className="text-sm font-medium text-foreground">{title}</h3>
          {subtitle ? <p className="text-xs text-muted-foreground">{subtitle}</p> : null}
        </div>
      }
      footer={footer}
      className="gap-0"
    >
      {loading ? (
        <div className="flex flex-col gap-3" aria-label="图表加载中">
          <Skeleton variant="block" className="h-40" />
        </div>
      ) : error ? (
        <ErrorState
          code={error.code}
          message={error.message}
          hint={error.hint}
          retryable={error.retryable}
          onRetry={error.onRetry}
        />
      ) : empty ? (
        <EmptyState title={emptyTitle} description={emptyDescription} />
      ) : (
        <div className="flex flex-col gap-2">
          {insufficient ? (
            <p className="rounded-md border border-warning/40 bg-warning/10 p-2 text-xs text-warning">
              {insufficientNote ?? "数据不足：仅展示当前可计算部分，结论可信度受限，未生成虚假精确结果。"}
            </p>
          ) : null}
          {children}
        </div>
      )}
    </Card>
  );
}
