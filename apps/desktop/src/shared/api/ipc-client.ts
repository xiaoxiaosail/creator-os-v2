/**
 * 统一 IPC 客户端（M0-N-03、docs/17 §3.2/§3.4/§8.2）。
 *
 * 所有页面 / 组件只经本封装调用后端命令，禁止直接 `invoke`（静态约束见
 * `shared/api/no-direct-invoke.test.ts`）。调用结果统一为 Ok / Err：
 *
 * - Ok：命令成功，data 为命令返回载荷；
 * - Err：失败，error 为归一化后的 AppError 信封（code/message/details?/trace_id?）。
 *
 * 长耗时约定（M0-F-04、docs/17 §7）：前端不设"超时判失败"固定阈值，不在前端把慢请求
 * 判为失败或取消；长任务由命令立即返回 job_id/task_id/run_id，进度经事件推送，
 * 取消走 `*_cancel` 命令。本封装只允许 warn 级耗时日志（可配置、不弹错）。
 */

import type { AppError } from "../../ipc/bindings";
import { normalizeAppError } from "./errors";

export type Ok<T> = { ok: true; data: T };
export type Err = { ok: false; error: AppError };
export type IpcResult<T> = Ok<T> | Err;

export interface InvokeOptions {
  /**
   * warn 级耗时日志阈值（毫秒）；达到阈值仅记录一条警告日志，
   * 不判失败、不取消、不影响 Ok/Err 结果（M0-F-04）。
   * 默认 3000ms；传 0 关闭耗时日志。
   */
  warnSlowAfterMs?: number;
  /** 自定义耗时记录；默认 `console.warn`。 */
  logElapsed?: (elapsedMs: number) => void;
}

const DEFAULT_WARN_SLOW_AFTER_MS = 3000;

/**
 * 经统一封装执行一条后端命令。
 *
 * `runner` 为绑定生成的命令函数（`commands.<name>`），封装层不拼接命令名字符串
 * （docs/17 §8.2）。本方法永不抛出异常：失败一律返回 `Err`，由调用方按 `ok` 分支处理。
 */
export async function invokeCommand<T>(
  runner: () => Promise<T>,
  options: InvokeOptions = {},
): Promise<IpcResult<T>> {
  const started = performance.now();
  try {
    const data = await runner();
    recordElapsed(performance.now() - started, options);
    return { ok: true, data };
  } catch (error) {
    recordElapsed(performance.now() - started, options);
    return { ok: false, error: normalizeAppError(error) };
  }
}

function recordElapsed(elapsedMs: number, options: InvokeOptions): void {
  const threshold = options.warnSlowAfterMs ?? DEFAULT_WARN_SLOW_AFTER_MS;
  if (!Number.isFinite(threshold) || elapsedMs < threshold) return;
  const log = options.logElapsed ?? ((ms: number) => console.warn(`[ipc] 命令耗时 ${Math.round(ms)}ms`));
  log(elapsedMs);
}
