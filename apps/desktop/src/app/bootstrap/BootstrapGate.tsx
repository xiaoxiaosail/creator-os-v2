/**
 * 启动闸门（docs/06 §17.2、docs/18 §1.4）：bootstrap 完成前渲染启动状态页，
 * 失败时留在启动错误页并允许重试；成功后再进入应用外壳。
 * 后台检查（NAS / 健康 / 索引）由后续健康卡片加载，不在此闸门等待。
 */

import type { ReactNode } from "react";
import { StartupPage } from "../../pages/StartupPage";
import { useBootstrap } from "./bootstrap-context";

export function BootstrapGate({ children }: { children: ReactNode }) {
  const { status, error, refetch } = useBootstrap();

  if (status === "loading") {
    return <StartupPage variant="loading" />;
  }
  if (status === "error") {
    return <StartupPage variant="error" error={error} onRetry={refetch} />;
  }
  return <>{children}</>;
}
