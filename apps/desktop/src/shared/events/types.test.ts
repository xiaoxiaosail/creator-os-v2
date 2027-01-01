import { describe, expect, it } from "vitest";
import { isCreatorEvent } from "./types";

const validEvent = {
  event_id: "evt-1",
  event_type: "project.created",
  event_version: 1,
  occurred_at: "2027-01-01T00:00:00.000Z",
  aggregate_type: "project",
  aggregate_id: "proj-1",
  payload: { name: "x" },
};

describe("isCreatorEvent 信封校验", () => {
  it("合法信封通过", () => {
    expect(isCreatorEvent(validEvent)).toBe(true);
  });

  it("缺字段 / 类型不符被丢弃", () => {
    expect(isCreatorEvent(null)).toBe(false);
    expect(isCreatorEvent("project.created")).toBe(false);
    expect(isCreatorEvent({ ...validEvent, event_id: undefined })).toBe(false);
    expect(isCreatorEvent({ ...validEvent, event_version: "1" })).toBe(false);
    expect(isCreatorEvent({ ...validEvent, aggregate_id: undefined })).toBe(false);
  });
});
