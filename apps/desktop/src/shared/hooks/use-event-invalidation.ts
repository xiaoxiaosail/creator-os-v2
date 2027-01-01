/**
 * 事件 → Query 失效联动（docs/06 §4.4、M0-F-07）。
 *
 * 事件命中映射表时按前缀失效对应查询缓存；映射表存 ref，避免对象身份变化导致重复订阅。
 * 事件只作为缓存失效信号，不作为业务数据写入的唯一来源。
 */

import { useEffect, useRef } from "react";
import type { QueryClient, QueryKey } from "@tanstack/react-query";
import { creatorEventBus } from "../events/event-bus";

export type EventInvalidationMap = Record<string, readonly QueryKey[]>;

export function useEventInvalidation(queryClient: QueryClient, mapping: EventInvalidationMap): void {
  const mappingRef = useRef(mapping);

  useEffect(() => {
    mappingRef.current = mapping;
  });

  useEffect(() => {
    const unsubscribe = creatorEventBus.subscribeAll((event) => {
      const prefixes = mappingRef.current[event.event_type];
      if (!prefixes || prefixes.length === 0) return;
      prefixes.forEach((prefix) => {
        queryClient.invalidateQueries({ queryKey: [...prefix] });
      });
    });
    return unsubscribe;
  }, [queryClient]);
}
