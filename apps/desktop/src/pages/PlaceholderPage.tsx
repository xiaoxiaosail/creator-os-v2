import { Inbox } from "lucide-react";
import { cn } from "../shared/lib/cn";

interface PlaceholderPageProps {
  title: string;
  description?: string;
  priority?: "P0" | "P1";
  emptyNote?: string;
}

/**
 * 骨架占位页：仅呈现页面标题、用途说明与显式空状态，不伪造任何业务数据。
 * 业务页面由后续任务卡按 docs/18 路由表接入真实数据与加载 / 错误状态。
 */
export function PlaceholderPage({ title, description, priority, emptyNote }: PlaceholderPageProps) {
  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center gap-3">
        <h1 className="text-2xl font-semibold text-foreground">{title}</h1>
        {priority ? (
          <span
            className={cn(
              "rounded-sm px-2 py-0.5 text-xs",
              priority === "P0" ? "bg-primary-soft text-primary" : "bg-surface-2 text-muted-foreground",
            )}
          >
            {priority}
          </span>
        ) : null}
      </header>

      {description ? <p className="max-w-3xl text-sm text-muted-foreground">{description}</p> : null}

      <div className="flex flex-1 items-center justify-center rounded-lg border border-dashed border-border bg-surface">
        <div className="flex max-w-sm flex-col items-center gap-2 px-6 text-center">
          <Inbox className="h-8 w-8 text-muted-foreground" aria-hidden="true" />
          <p className="text-sm text-muted-foreground">
            {emptyNote ?? "当前为路由骨架占位页：本页业务内容与数据由后续任务接入，此处不展示示例数据。"}
          </p>
        </div>
      </div>
    </section>
  );
}
