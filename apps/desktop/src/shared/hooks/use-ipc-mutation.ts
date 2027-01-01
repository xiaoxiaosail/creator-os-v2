/**
 * IPC 变更 Hook：mutation 约定与失效联动（M0-F-07、docs/06 §4.4）。
 *
 * - 变更命令经统一 `invokeCommand` 执行，Err 抛归一化 AppError；
 * - 成功后按 `invalidate.prefixes` 失效对应查询缓存（前缀匹配）；
 * - 变更不进入全局 UI 状态库；M0 全局 UI 状态只用 React 内置 + 05 §13.5 持久化。
 */

import { useMutation, type QueryClient, type QueryKey } from "@tanstack/react-query";
import { invokeCommand } from "../api/ipc-client";
import type { AppError } from "../../ipc/bindings";

export interface MutationInvalidation {
  queryClient: QueryClient;
  /** 变更成功后要失效的 query key 前缀（前缀匹配）。 */
  prefixes: readonly QueryKey[];
}

export interface MutationDeps<TData, TVars> {
  invalidate?: MutationInvalidation;
  /** 变更成功后的回调（在缓存失效之后执行）。 */
  onSuccess?: (data: TData, vars: TVars) => void;
}

export function useIpcMutation<TData, TVars = void>(
  runner: (vars: TVars) => Promise<TData>,
  deps?: MutationDeps<TData, TVars>,
) {
  return useMutation<TData, AppError, TVars, unknown>({
    mutationFn: async (vars: TVars) => {
      const result = await invokeCommand(() => runner(vars));
      if (!result.ok) throw result.error;
      return result.data;
    },
    onSuccess: (data, vars) => {
      const invalidation = deps?.invalidate;
      if (invalidation) {
        invalidation.prefixes.forEach((prefix) => {
          invalidation.queryClient.invalidateQueries({ queryKey: [...prefix] });
        });
      }
      deps?.onSuccess?.(data, vars);
    },
  });
}
