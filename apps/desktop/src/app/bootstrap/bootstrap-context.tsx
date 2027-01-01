/**
 * 启动 bootstrap 上下文（docs/06 §17.2、docs/17 §5.1、docs/05 §13.2）。
 *
 * `app_bootstrap` 只返回渲染外壳所需的系统级摘要；NAS / 健康检查 / 索引重建等
 * 后台检查延后到健康卡片，bootstrap 不阻塞主窗口呈现。
 */

import { createContext, useContext, type ReactNode } from "react";
import { commands, type AppError, type BootstrapPayload } from "../../ipc/bindings";
import { useIpcQuery } from "../../shared/hooks";

export type BootstrapStatus = "loading" | "success" | "error";

export interface BootstrapState {
  status: BootstrapStatus;
  payload: BootstrapPayload | null;
  error: AppError | null;
  refetch: () => void;
}

const BOOTSTRAP_KEY = ["system", "bootstrap"] as const;

const BootstrapContext = createContext<BootstrapState | null>(null);

/** 未挂载 Provider 时的安全默认值（测试 / 局部复用场景）。 */
const FALLBACK_STATE: BootstrapState = {
  status: "loading",
  payload: null,
  error: null,
  refetch: () => undefined,
};

export function BootstrapProvider({ children }: { children: ReactNode }) {
  const query = useIpcQuery<BootstrapPayload>([...BOOTSTRAP_KEY], () => commands.appBootstrap());

  const state: BootstrapState = {
    status: query.isPending ? "loading" : query.isError ? "error" : "success",
    payload: query.data ?? null,
    error: query.error ?? null,
    refetch: () => void query.refetch(),
  };

  return <BootstrapContext.Provider value={state}>{children}</BootstrapContext.Provider>;
}

/** 读取 bootstrap 状态；无 Provider 时返回加载中默认态，不抛错。 */
export function useBootstrap(): BootstrapState {
  return useContext(BootstrapContext) ?? FALLBACK_STATE;
}
