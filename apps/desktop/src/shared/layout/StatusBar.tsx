import { useCallback, useState } from "react";
import { commands, type AppError, type PongPayload } from "../../ipc/bindings";
import { describeError, invokeCommand } from "../api";
import { useIpcQuery } from "../hooks";
import {
  SYSTEM_KEYS,
  fetchDatabaseStatus,
  fetchHealth,
  healthStatusMeta,
  type HealthTone,
} from "../../features/system/system-data";
import { cn } from "../lib/cn";

type PingState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "success"; message: string }
  | { status: "error"; error: AppError };

/** 健康状态色调 → 状态栏文本色（与 StatusBadge 同一套注册表口径，docs/20 §3.1）。 */
const TONE_TEXT: Record<HealthTone, string> = {
  success: "text-success",
  warning: "text-warning",
  danger: "text-danger",
  neutral: "text-muted-foreground",
  primary: "text-secondary",
};

/**
 * 单段状态展示三态（docs/20 状态规范）：
 * - pending：加载中显示 `…`；
 * - error：显示「获取失败」并保留归一化错误摘要到 title，不吞错、不崩溃；
 * - 无数据：显示 `—`，不伪造「健康 / 已连接」。
 */
interface SegmentView {
  text: string;
  className: string;
  title?: string;
}

function healthSegment(status: string | null | undefined, pending: boolean, failed: boolean, detail?: string | null): SegmentView {
  if (pending) return { text: "…", className: "text-muted-foreground" };
  if (failed) return { text: "获取失败", className: "text-danger", title: detail ?? undefined };
  if (!status) return { text: "—", className: "text-muted-foreground" };
  const meta = healthStatusMeta(status);
  return { text: meta.label, className: TONE_TEXT[meta.tone], title: detail ?? undefined };
}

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
 * 数据库、NAS、后台任务取自系统健康快照（`app_health_get`）真实返回；数据库迁移 head
 * 取自 `database_status_get`；同步状态命令后端尚未提供，缺失字段显示 `—`，不伪造连接状态。
 */
export function StatusBar() {
  const healthQuery = useIpcQuery(SYSTEM_KEYS.health, fetchHealth);
  const dbQuery = useIpcQuery(SYSTEM_KEYS.database, fetchDatabaseStatus);

  const items = healthQuery.data?.items ?? [];
  const itemOf = (name: string) => items.find((item) => item.name === name);
  const dbItem = itemOf("db");
  const nasItem = itemOf("nas");
  const jobsItem = itemOf("background_jobs");

  const healthErrorText = healthQuery.error ? describeError(healthQuery.error) : undefined;

  const dbView = healthSegment(dbItem?.status, healthQuery.isPending, healthQuery.isError, dbItem?.detail);
  const nasView = healthSegment(nasItem?.status, healthQuery.isPending, healthQuery.isError, nasItem?.detail);
  const jobsView = healthSegment(jobsItem?.status, healthQuery.isPending, healthQuery.isError, jobsItem?.detail);

  const migrationText = (): string => {
    if (dbQuery.isPending) return "";
    if (dbQuery.isError) return "（迁移状态获取失败）";
    const db = dbQuery.data;
    if (!db) return "（迁移 —）";
    const head = db.schema_version > 0 ? `v${db.schema_version}` : "—";
    const failed = db.failed_migrations > 0 ? ` · ${db.failed_migrations} 项失败` : "";
    return `（迁移 ${head}${failed}）`;
  };

  return (
    <footer className="flex h-[var(--layout-statusbar-height)] items-center gap-4 border-t border-border bg-surface px-4 text-xs text-muted-foreground">
      <span data-testid="status-db" title={dbView.title}>
        数据库：<span className={dbView.className}>{dbView.text}</span>
        <span className="text-muted-foreground">{migrationText()}</span>
      </span>
      <span data-testid="status-nas" title={nasView.title}>
        NAS：<span className={nasView.className}>{nasView.text}</span>
      </span>
      <span data-testid="status-sync" title="同步状态命令尚未接入，暂以占位展示">同步：—</span>
      <span data-testid="status-jobs" title={jobsView.title}>
        后台任务：<span className={jobsView.className}>{jobsView.text}</span>
      </span>
      {healthErrorText ? (
        <span className="text-danger" title={healthErrorText}>
          健康快照获取失败
        </span>
      ) : null}
      <div className="ml-auto flex items-center gap-4">
        <PingConnection />
        <span>版本 0.1.0</span>
      </div>
    </footer>
  );
}
