/**
 * 错误边界兜底 UI（docs/05 §10.5、§13.4）：原因 + 影响 + 可重试 / 替代路径；
 * 只展示归一化文案、错误码与 trace_id，不展示堆栈。
 */

import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { AlertCircle, Check, Copy, Home, RefreshCw } from "lucide-react";
import type { AppError } from "../../ipc/bindings";
import { describeError } from "../../shared/api/errors";
import { Button } from "../../shared/ui/button/Button";

export interface ErrorFallbackProps {
  error: AppError;
  onReset: () => void;
  level?: "root" | "route";
}

export function ErrorFallback({ error, onReset, level = "route" }: ErrorFallbackProps) {
  const navigate = useNavigate();
  const [copied, setCopied] = useState(false);

  const copyDiagnostics = async () => {
    const lines = [
      `错误码：${error.code}`,
      `错误：${error.message}`,
      error.trace_id ? `trace_id：${error.trace_id}` : null,
    ].filter(Boolean);
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      setCopied(true);
    } catch {
      // 剪贴板不可用（如非安全上下文）时静默降级，不抛出原始错误。
    }
  };

  return (
    <section className="flex h-full flex-col items-center justify-center gap-4 p-6">
      <AlertCircle className="h-10 w-10 text-danger" aria-hidden="true" />
      <h1 className="text-2xl font-semibold text-foreground">
        {level === "root" ? "应用出现异常" : "页面出现异常"}
      </h1>
      <p className="max-w-md text-center text-sm text-muted-foreground">{describeError(error)}</p>
      <p className="text-xs text-muted-foreground">
        错误码：{error.code}
        {error.trace_id ? ` · trace_id：${error.trace_id}` : ""}
      </p>
      <div className="flex flex-wrap items-center justify-center gap-2">
        <Button type="button" variant="secondary" size="sm" onClick={onReset}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          重新加载此页
        </Button>
        <Button type="button" variant="ghost" size="sm" onClick={() => navigate("/")}>
          <Home className="h-3.5 w-3.5" aria-hidden="true" />
          返回工作台
        </Button>
        <Button type="button" variant="ghost" size="sm" onClick={() => void copyDiagnostics()}>
          {copied ? (
            <Check className="h-3.5 w-3.5 text-success" aria-hidden="true" />
          ) : (
            <Copy className="h-3.5 w-3.5" aria-hidden="true" />
          )}
          {copied ? "已复制" : "复制诊断信息"}
        </Button>
      </div>
    </section>
  );
}
