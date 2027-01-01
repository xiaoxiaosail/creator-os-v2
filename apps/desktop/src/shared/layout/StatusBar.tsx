import { useState } from "react";
import { commands } from "../../ipc/bindings";
import { cn } from "../lib/cn";

type PingState = "idle" | "loading" | "success" | "error";

/**
 * 保留脚手架示例命令 app_ping 的前端入口（W0-2026-12-31-02 ①，供 W8 M0 实机取证）：
 * 点击触发一次 IPC 调用，展示返回结果或错误；不绕过统一绑定直接 invoke。
 */
function PingConnection() {
  const [state, setState] = useState<PingState>("idle");
  const [message, setMessage] = useState<string | null>(null);

  const run = async () => {
    setState("loading");
    setMessage(null);
    try {
      const value = await commands.appPing();
      setState("success");
      setMessage(value.message);
    } catch (error) {
      setState("error");
      const envelope = error as { message?: string; code?: string } | null;
      setMessage(envelope?.message ?? String(error));
    }
  };

  return (
    <div className="flex items-center gap-2" data-testid="app-ping">
      <button
        type="button"
        onClick={run}
        disabled={state === "loading"}
        className="rounded-sm border border-border px-2 py-0.5 text-xs text-secondary hover:bg-surface-2 disabled:opacity-50"
      >
        测试连接
      </button>
      {message ? (
        <span
          data-testid="app-ping-result"
          className={cn(
            "text-xs",
            state === "error" ? "text-danger" : state === "success" ? "text-success" : "text-muted-foreground",
          )}
        >
          {state === "success" ? `返回：${message}` : `错误：${message}`}
        </span>
      ) : (
        <span className="text-xs text-muted-foreground">
          {state === "loading" ? "连接中…" : "IPC 未测试"}
        </span>
      )}
    </div>
  );
}

/**
 * 底部状态栏（docs/03 §2.1、docs/18 §2.1）：数据库 / NAS / 同步 / 后台任务 / 版本。
 * 各连接状态由后续系统管理与任务任务接入；骨架阶段显式标注“未接入”，不伪造状态值。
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
