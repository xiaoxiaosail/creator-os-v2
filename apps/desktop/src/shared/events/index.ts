/** 事件分发出口（M0-N-04）。 */

export { attachCreatorEventSource, CREATOR_EVENTS_CHANNEL } from "./channel";
export { creatorEventBus, EventBus, WILDCARD, type EventHandler } from "./event-bus";
export { isCreatorEvent, type CreatorEvent } from "./types";
