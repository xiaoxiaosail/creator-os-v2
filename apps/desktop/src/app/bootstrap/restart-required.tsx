/**
 * 「需要重启」信号与提示条（W1-05 `restore_execute.restart_required`、docs/05 §10.1 Banner）。
 *
 * 恢复执行使进程内数据库连接失效后，后端拒绝备份 / 恢复 / 写入直到重启；
 * 前端展示持续横幅，不自动关闭，也不在前端伪造重启命令。
 * 具体恢复命令接入归 W4-08 系统管理页，本模块只提供状态与展示。
 */

import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { Banner } from "../../shared/ui/banner/Banner";

interface RestartRequiredState {
  restartRequired: boolean;
  markRestartRequired: () => void;
  clearRestartRequired: () => void;
}

const RestartRequiredContext = createContext<RestartRequiredState | null>(null);

const FALLBACK_STATE: RestartRequiredState = {
  restartRequired: false,
  markRestartRequired: () => undefined,
  clearRestartRequired: () => undefined,
};

export function RestartRequiredProvider({ children }: { children: ReactNode }) {
  const [restartRequired, setRestartRequired] = useState(false);
  const markRestartRequired = useCallback(() => setRestartRequired(true), []);
  const clearRestartRequired = useCallback(() => setRestartRequired(false), []);

  const value = useMemo<RestartRequiredState>(
    () => ({ restartRequired, markRestartRequired, clearRestartRequired }),
    [restartRequired, markRestartRequired, clearRestartRequired],
  );

  return (
    <RestartRequiredContext.Provider value={value}>{children}</RestartRequiredContext.Provider>
  );
}

/** 读取重启信号；无 Provider 时返回未触发默认态，不抛错。 */
export function useRestartRequired(): RestartRequiredState {
  return useContext(RestartRequiredContext) ?? FALLBACK_STATE;
}

/** 持久横幅：仅在需要重启时渲染，不提供自动关闭。 */
export function RestartRequiredBanner() {
  const { restartRequired } = useRestartRequired();
  if (!restartRequired) return null;

  return (
    <Banner
      type="warning"
      title="需要重启应用"
      description="恢复操作已使当前数据库连接失效，请重启应用后再进行备份、恢复或写入操作；在此之前相关操作可能被后端拒绝。"
      className="m-4 mb-0"
    />
  );
}
