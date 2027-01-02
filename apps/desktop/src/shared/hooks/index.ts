/** 前端 Query / 事件订阅 Hook 出口（M0-F-07、M0-N-04）。 */

export { createQueryClient } from "./query-client";
export {
  queryDetailKey,
  queryListKey,
  querySubResourceKey,
  stableParams,
} from "./query-keys";
export { useIpcQuery } from "./use-ipc-query";
export { useIpcMutation, type MutationInvalidation } from "./use-ipc-mutation";
export { useCreatorEvent, useCreatorEventsBootstrap } from "./use-event-subscription";
export { useEventInvalidation, type EventInvalidationMap } from "./use-event-invalidation";
export {
  useMediaQuery,
  BREAKPOINT_NARROW,
  BREAKPOINT_BELOW_SIDEBAR,
} from "./use-media-query";
