/**
 * Tauri 事件源接入（docs/17 §6.1：前端统一注册一个监听器，按 event_type 分发）。
 *
 * 渲染进程只经本模块接入后端事件通道；其余代码通过 `event-bus` /
 * `useCreatorEvent` 订阅，不直接调用 `listen`。事件信封校验失败则丢弃。
 */

import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isCreatorEvent, type CreatorEvent } from "./types";

/**
 * 后端事件通道名。后端 Worker 投递 Outbox 事件时统一 emit 到本通道；
 * 与事件信封（`event.rs`）配套，属前后端约定的前端唯一入口。
 */
export const CREATOR_EVENTS_CHANNEL = "creator:events";

/**
 * 挂载单一事件监听器；返回退订函数。
 * 多次调用会各自返回独立退订；应用启动时由 `useCreatorEventsBootstrap` 挂载一次。
 */
export async function attachCreatorEventSource(
  handler: (event: CreatorEvent) => void,
): Promise<() => void> {
  const unlisten: UnlistenFn = await listen<CreatorEvent>(CREATOR_EVENTS_CHANNEL, (event) => {
    if (isCreatorEvent(event.payload)) handler(event.payload);
  });
  return () => {
    void unlisten();
  };
}
