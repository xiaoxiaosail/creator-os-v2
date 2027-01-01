/**
 * 全局错误边界（docs/05 §10.5、§13.4、docs/18 §5）。
 *
 * - 捕获未处理的渲染异常，归一化为安全 AppError 信封，不把堆栈 / 内部路径暴露给用户；
 * - 路由级边界保留导航、状态栏与其他页面可用；根边界兜底防止整窗白屏；
 * - 提供「重新加载此页」「返回工作台」「复制诊断信息」。
 */

import { Component, type ErrorInfo, type ReactNode } from "react";
import type { AppError } from "../../ipc/bindings";
import { normalizeAppError } from "../../shared/api/errors";
import { ErrorFallback, type ErrorFallbackProps } from "./ErrorFallback";

export interface AppErrorBoundaryProps {
  children: ReactNode;
  /** 边界层级：root 为整窗兜底；route 为路由内容隔离（保留外壳）。 */
  level?: "root" | "route";
  /** 覆盖默认兜底 UI（测试或特殊场景）。 */
  fallback?: (error: AppError, reset: () => void) => ReactNode;
  /** 边界重置后回调（父级可借此刷新外部数据 / 重试一次）。 */
  onReset?: () => void;
}

interface AppErrorBoundaryState {
  error: AppError | null;
}

export class AppErrorBoundary extends Component<AppErrorBoundaryProps, AppErrorBoundaryState> {
  state: AppErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: unknown): AppErrorBoundaryState {
    return { error: normalizeAppError(error) };
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error("[error-boundary] 渲染异常", normalizeAppError(error), info.componentStack);
  }

  private reset = () => {
    this.setState({ error: null });
    this.props.onReset?.();
  };

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;

    if (this.props.fallback) {
      return this.props.fallback(error, this.reset);
    }

    const fallbackProps: ErrorFallbackProps = {
      error,
      onReset: this.reset,
      level: this.props.level ?? "route",
    };
    return <ErrorFallback {...fallbackProps} />;
  }
}
