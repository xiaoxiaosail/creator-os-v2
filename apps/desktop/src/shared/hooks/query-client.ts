/**
 * QueryClient 工厂与默认配置（M0-F-07、docs/06 §4.4、docs/20 §6）。
 *
 * - 重试：仅可重试错误码（DB_BUSY / PROVIDER_TIMEOUT / PROVIDER_RATE_LIMITED）最多重试 2 次，
 *   其余错误不自动重试，由调用方决定是否展示重试入口。
 * - 缓存：staleTime 30s、gcTime 5min；不缓存敏感数据（key 约定见 `query-keys.ts`）。
 * - 窗口聚焦不自动重拉（桌面端路由切换即显式取数），断线重连后重拉。
 */

import { QueryClient } from "@tanstack/react-query";
import type { AppError } from "../../ipc/bindings";
import { isRetryableError } from "../api/errors";

const RETRY_LIMIT = 2;

export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        retry: (failureCount: number, error: unknown) => {
          if (failureCount >= RETRY_LIMIT) return false;
          return isRetryableError(error as AppError);
        },
        staleTime: 30_000,
        gcTime: 5 * 60_000,
        refetchOnWindowFocus: false,
        refetchOnReconnect: true,
      },
      mutations: {
        retry: 0,
      },
    },
  });
}
