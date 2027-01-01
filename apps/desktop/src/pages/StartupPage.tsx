import { AlertCircle, RefreshCw } from "lucide-react";
import type { AppError } from "../ipc/bindings";
import { describeError } from "../shared/api/errors";
import { Button } from "../shared/ui/button/Button";

interface StartupPageProps {
  /** 加载中 / 启动检查失败；默认加载中（兼容直接访问 `/startup` 路由）。 */
  variant?: "loading" | "error";
  error?: AppError | null;
  onRetry?: () => void;
}

/**
 * 启动加载 / 恢复检查状态页（docs/18 §5、docs/05 §13.2）。
 * bootstrap 失败时展示归一化错误与 trace_id，提供重试；不展示堆栈与内部路径。
 */
export function StartupPage({ variant = "loading", error, onRetry }: StartupPageProps) {
  if (variant === "error" && error) {
    return (
      <section className="flex h-full flex-col items-center justify-center gap-4 p-6">
        <AlertCircle className="h-8 w-8 text-danger" aria-hidden="true" />
        <h1 className="text-2xl font-semibold text-foreground">启动检查未通过</h1>
        <p className="max-w-md text-center text-sm text-muted-foreground">{describeError(error)}</p>
        <p className="text-xs text-muted-foreground">
          错误码：{error.code}
          {error.trace_id ? ` · trace_id：${error.trace_id}` : ""}
        </p>
        {onRetry ? (
          <Button type="button" variant="secondary" onClick={onRetry}>
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            重试启动检查
          </Button>
        ) : null}
      </section>
    );
  }

  return (
    <section className="flex h-full flex-col items-center justify-center gap-4 p-6">
      <RefreshCw className="h-8 w-8 animate-spin text-muted-foreground" aria-hidden="true" />
      <h1 className="text-2xl font-semibold text-foreground">正在启动…</h1>
      <p className="max-w-md text-center text-sm text-muted-foreground">
        正在加载本地数据库与上次会话；后台 NAS、健康检查与索引恢复不阻塞本次启动，完成后进入工作台。
      </p>
    </section>
  );
}
