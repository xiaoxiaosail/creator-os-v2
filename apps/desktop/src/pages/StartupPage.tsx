import { RefreshCw } from "lucide-react";

/**
 * 启动加载 / 恢复检查占位页（docs/18 §5）。
 * 真实启动检查（数据库迁移、恢复上次路由与面板状态）由后续任务接入。
 */
export function StartupPage() {
  return (
    <section className="flex h-full flex-col items-center justify-center gap-4 p-6">
      <RefreshCw className="h-8 w-8 animate-spin text-muted-foreground" aria-hidden="true" />
      <h1 className="text-2xl font-semibold text-foreground">正在启动…</h1>
      <p className="max-w-md text-center text-sm text-muted-foreground">
        首次启动、数据库迁移与状态恢复检查的占位页；完成后将跳回原目标路由或工作台。当前未接入真实启动流程。
      </p>
    </section>
  );
}
