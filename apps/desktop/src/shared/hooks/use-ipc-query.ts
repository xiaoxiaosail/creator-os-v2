/**
 * IPC 查询 Hook：TanStack Query + 统一 IPC 客户端的约定接入（M0-F-07）。
 *
 * 查询函数内部经 `invokeCommand` 执行；Ok 取 data，Err 抛归一化 AppError，
 * 交由 Query 的 error 状态 / 重试约定处理。业务页面（W4-04 起）经本 Hook 取数，
 * 不直接调用 `invokeCommand`，也不直接 `invoke`。
 */

import { useQuery, type QueryKey, type UseQueryOptions } from "@tanstack/react-query";
import { invokeCommand, type IpcResult } from "../api/ipc-client";
import type { AppError } from "../../ipc/bindings";

export function useIpcQuery<TData>(
  queryKey: QueryKey,
  runner: () => Promise<TData>,
  options?: Partial<UseQueryOptions<TData, AppError>>,
) {
  return useQuery<TData, AppError>({
    ...options,
    queryKey: [...queryKey],
    queryFn: async () => {
      const result: IpcResult<TData> = await invokeCommand(runner);
      if (!result.ok) throw result.error;
      return result.data;
    },
  });
}
