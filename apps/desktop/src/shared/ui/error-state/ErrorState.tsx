import type { ReactNode } from "react";
import { AlertCircle, RefreshCw } from "lucide-react";
import { Button } from "../button/Button";

export interface ErrorStateProps {
  /** 错误码（可重试类错误由调用方按 code 映射；不在前端展示堆栈）。 */
  code?: string;
  message: string;
  /** 影响范围 / 建议处理方式。 */
  hint?: string;
  /** 是否可重试；可重试时展示重试按钮。 */
  retryable?: boolean;
  onRetry?: () => void;
  children?: ReactNode;
}

/** 错误状态（docs/20 §2 ErrorState、docs/05 §10.5）：展示原因、影响、是否可重试与建议处理。 */
export function ErrorState({ code, message, hint, retryable = false, onRetry, children }: ErrorStateProps) {
  return (
    <div className="flex flex-col items-center gap-2 rounded-lg border border-danger/20 bg-danger/5 px-6 py-10 text-center">
      <AlertCircle className="h-8 w-8 text-danger" aria-hidden="true" />
      <p className="text-sm font-medium text-foreground">{message}</p>
      {code ? <p className="text-xs text-muted-foreground">错误码：{code}</p> : null}
      {hint ? <p className="max-w-sm text-xs text-muted-foreground">{hint}</p> : null}
      {retryable ? (
        <Button type="button" variant="secondary" size="sm" onClick={onRetry} className="mt-2">
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          重试
        </Button>
      ) : null}
      {children}
    </div>
  );
}
