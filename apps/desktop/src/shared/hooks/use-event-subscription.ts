/**
 * 事件订阅 Hook（docs/17 §6.1/§8、M0-N-04）。
 *
 * - `useCreatorEvent`：组件级订阅指定事件类型，卸载自动退订，StrictMode 双挂载不残留；
 * - `useCreatorEventsBootstrap`：应用级挂载单一 Tauri 事件源到总线，只挂载一次。
 */

import { useEffect, type DependencyList } from "react";
import { attachCreatorEventSource } from "../events/channel";
import { creatorEventBus, type EventHandler } from "../events/event-bus";

export function useCreatorEvent(
  eventType: string,
  handler: EventHandler,
  deps?: DependencyList,
): void {
  useEffect(
    () => {
      const unsubscribe = creatorEventBus.subscribe(eventType, handler);
      return unsubscribe;
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [eventType, ...(deps ?? [])],
  );
}

export function useCreatorEventsBootstrap(): void {
  useEffect(() => {
    // 测试 / 纯浏览器环境无 Tauri 运行时，不挂载事件源，也不记错误日志（生产环境注入 __TAURI_INTERNALS__）。
    if (!tauriRuntimeAvailable()) return;

    let unlisten: (() => void) | undefined;
    let cancelled = false;

    attachCreatorEventSource((event) => {
      creatorEventBus.dispatch(event);
    })
      .then((cleanup) => {
        if (cancelled) {
          cleanup();
          return;
        }
        unlisten = cleanup;
      })
      .catch((error) => {
        // 渲染进程未接入 Tauri 运行时（如测试环境）时不阻断应用启动。
        console.error("[events] 挂载事件源失败", error);
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);
}

/** 判断当前是否运行在 Tauri 渲染进程内（v2 注入 `__TAURI_INTERNALS__`）。 */
function tauriRuntimeAvailable(): boolean {
  if (typeof window === "undefined") return false;
  const w = window as unknown as Record<string, unknown>;
  return Boolean(w.__TAURI_INTERNALS__ ?? w.__TAURI__);
}
