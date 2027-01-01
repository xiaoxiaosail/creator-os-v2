import { useCallback, useState } from "react";
import { commands, type AppError, type PongPayload } from "../../ipc/bindings";
import { describeError, invokeCommand } from "../api";
import { cn } from "../lib/cn";

type PingState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "success"; message: string }
  | { status: "error"; error: AppError };

/**
 * 保留脚手架示例命令 app_ping 的前端入口（W0-2026-12-31-02 ①，供 W8 M0 实机取证）。
 * 调用统一经 `invokeCommand` 封装（M0-N-03）：Ok 取返回载荷，Err 展示归一化错误信封，
 * 不在组件内直接 `invoke`，也不拼接原始错误字符串。
 */
function PingConnection() {
  const [state, setState] = useState<PingState>({ status: "idle" });

  const run = useCallback(async () => {
    setState({ status: "loading" });
    const result = await invokeCommand<PongPayload>(commands.appPing);
    if (result.ok) {
      setState({ status: "success", message: result.data.message });
    } else {
      setState({ status: "error", error: result.error });
    }
  }, []);

  const resultText =
    state.status === "success"
      ? `返回：${state.message}`
      : state.status === "error"
        ? describeError(state.error)
        : null;

  return (
    <div className="flex items-center gap-2" data-testid="app-ping">
      <button
        type="button"
        onClick={() => void run()}
        disabled={state.status === "loading"}
        className="rounded-sm border border-border px-2 py-0.5 text-xs text-secondary hover:bg-surface-2 disabled:opacity-50"
      >
        测试连接
      </button>
      {resultText ? (
        <span
          data-testid="app-ping-result"
          className={cn(
            "text-xs",
            state.status === "error"
              ? "text-danger"
              : state.status === "success"
                ? "text-success"
                : "text-muted-foreground",
          )}
        >
          {resultText}
          {state.status === "error" && state.error.trace_id ? `（${state.error.trace_id}）` : null}
        </span>
      ) : (
        <span className="text-xs text-muted-foreground">
          {state.status === "loading" ? "连接中…" : "IPC 未测试"}
        </span>
      )}
    </div>
  );
}

/**
 * 底部状态栏（docs/03 §2.1、docs/18 §2.1）：数据库 / NAS / 同步 / 后台任务 / 版本。
 * 各连接状态由后续系统管理与任务接入；骨架阶段显式标注“未接入”，不伪造状态值。
 */
export function StatusBar() {
  return (
    <footer className="flex h-[var(--layout-statusbar-height)] items-center gap-4 border-t border-border bg-surface px-4 text-xs text-muted-foreground">
      <span>数据库：未接入</span>
      <span>NAS：未接入</span>
      <span>同步：未接入</span>
      <span>后台任务：未接入</span>
      <div className="ml-auto flex items-center gap-4">
        <PingConnection />
        <span>版本 0.1.0</span>
      </div>
    </footer>
  );
}
