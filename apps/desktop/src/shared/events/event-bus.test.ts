import { describe, expect, it, vi } from "vitest";
import { EventBus, type EventHandler } from "./event-bus";
import type { CreatorEvent } from "./types";

function makeEvent(eventId: string, eventType = "project.created"): CreatorEvent {
  return {
    event_id: eventId,
    event_type: eventType,
    event_version: 1,
    occurred_at: "2027-01-01T00:00:00.000Z",
    aggregate_type: "project",
    aggregate_id: "proj-1",
  };
}

describe("EventBus 事件分发（M0-N-04、StrictMode 安全）", () => {
  it("订阅者收到匹配事件类型，退订后不再收到", () => {
    const bus = new EventBus();
    const handler = vi.fn();
    const unsubscribe = bus.subscribe("project.created", handler);

    bus.dispatch(makeEvent("e1"));
    expect(handler).toHaveBeenCalledTimes(1);

    unsubscribe();
    bus.dispatch(makeEvent("e2"));
    expect(handler).toHaveBeenCalledTimes(1);
  });

  it("通配订阅收到全部事件", () => {
    const bus = new EventBus();
    const wildcard = vi.fn();
    bus.subscribeAll(wildcard);

    bus.dispatch(makeEvent("e1", "project.created"));
    bus.dispatch(makeEvent("e2", "asset.location_changed"));
    expect(wildcard).toHaveBeenCalledTimes(2);
  });

  it("按 event_id 幂等去重：重复事件不重复派发", () => {
    const bus = new EventBus();
    const handler = vi.fn();
    bus.subscribe("project.created", handler);

    const event = makeEvent("dup-1");
    expect(bus.dispatch(event)).toBe(true);
    expect(bus.dispatch(event)).toBe(false);
    expect(handler).toHaveBeenCalledTimes(1);
  });

  it("单个订阅者异常不阻断其余订阅者", () => {
    const bus = new EventBus();
    const bad: EventHandler = () => {
      throw new Error("boom");
    };
    const good = vi.fn();
    bus.subscribe("project.created", bad);
    bus.subscribe("project.created", good);

    expect(() => bus.dispatch(makeEvent("e1"))).not.toThrow();
    expect(good).toHaveBeenCalledTimes(1);
  });

  it("StrictMode 双挂载 / 卸载：退订幂等，不残留监听", () => {
    const bus = new EventBus();
    const handler = vi.fn();

    // 模拟第一次挂载 → 卸载 → 第二次挂载
    const off1 = bus.subscribe("project.created", handler);
    off1();
    off1(); // 重复退订幂等

    const off2 = bus.subscribe("project.created", handler);
    bus.dispatch(makeEvent("e1"));
    expect(handler).toHaveBeenCalledTimes(1);
    off2();
  });
});
