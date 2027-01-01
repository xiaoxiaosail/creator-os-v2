/**
 * 前端事件分发总线（docs/17 §6.1/§8、M0-N-04）。
 *
 * - 单一 Tauri 事件源接入后，按 `event_type` 分发给订阅者；`*` 为通配订阅。
 * - 按 `event_id` 幂等去重（有界 LRU），重复事件不重复派发。
 * - 订阅返回退订函数；退订幂等，StrictMode 双挂载 / 卸载不残留监听、不重复触发。
 */

import type { CreatorEvent } from "./types";

export type EventHandler = (event: CreatorEvent) => void;

/** 通配事件类型：订阅全部事件。 */
export const WILDCARD = "*" as const;

const MAX_DEDUP_IDS = 500;

export class EventBus {
  private readonly handlers = new Map<string, Set<EventHandler>>();
  private readonly seenIds = new Set<string>();

  /** 订阅指定事件类型；返回退订函数（可重复调用，幂等）。 */
  subscribe(eventType: string, handler: EventHandler): () => void {
    let set = this.handlers.get(eventType);
    if (!set) {
      set = new Set();
      this.handlers.set(eventType, set);
    }
    set.add(handler);
    let disposed = false;
    return () => {
      if (disposed) return;
      disposed = true;
      set?.delete(handler);
      if (set && set.size === 0) this.handlers.delete(eventType);
    };
  }

  /** 订阅全部事件（通配）。 */
  subscribeAll(handler: EventHandler): () => void {
    return this.subscribe(WILDCARD, handler);
  }

  /**
   * 派发事件；重复 `event_id` 返回 `false` 并丢弃。
   * 先按具体类型分发，再走通配订阅；单个订阅者异常不阻断其余订阅者。
   */
  dispatch(event: CreatorEvent): boolean {
    if (this.seenIds.has(event.event_id)) return false;
    this.seenIds.add(event.event_id);
    if (this.seenIds.size > MAX_DEDUP_IDS) {
      const oldest = this.seenIds.values().next().value;
      if (oldest !== undefined) this.seenIds.delete(oldest);
    }

    const specific = this.handlers.get(event.event_type);
    if (specific) this.invokeAll(specific, event);
    const wildcard = this.handlers.get(WILDCARD);
    if (wildcard) this.invokeAll(wildcard, event);
    return true;
  }

  /** 仅供测试：清空全部订阅与去重记录。 */
  clear(): void {
    this.handlers.clear();
    this.seenIds.clear();
  }

  private invokeAll(set: Set<EventHandler>, event: CreatorEvent): void {
    for (const handler of set) {
      try {
        handler(event);
      } catch (error) {
        console.error("[events] 订阅者处理事件失败", error);
      }
    }
  }
}

/** 进程内全局事件总线单例。 */
export const creatorEventBus = new EventBus();
