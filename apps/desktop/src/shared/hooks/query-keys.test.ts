import { describe, expect, it } from "vitest";
import { queryDetailKey, queryListKey, querySubResourceKey, stableParams } from "./query-keys";

describe("stableParams 参数序列化约定", () => {
  it("参数顺序无关，按键名排序后输出相同 JSON", () => {
    expect(stableParams({ status: "active", page: 1 })).toBe(stableParams({ page: 1, status: "active" }));
  });

  it("剔除 undefined 参数", () => {
    expect(stableParams({ a: 1, b: undefined })).toBe(stableParams({ a: 1 }));
  });

  it("空参数返回空串", () => {
    expect(stableParams()).toBe("");
    expect(stableParams({})).toBe("");
  });
});

describe("query key 构造", () => {
  it("列表 key 带稳定参数", () => {
    expect(queryListKey("project", "list", { page: 1, status: "active" })).toEqual([
      "project",
      "list",
      stableParams({ page: 1, status: "active" }),
    ]);
  });

  it("单实体 key 形状为 [模块, 资源, detail, id]", () => {
    expect(queryDetailKey("project", "project", "proj-1")).toEqual(["project", "project", "detail", "proj-1"]);
  });

  it("子资源 key 追加子资源名", () => {
    expect(querySubResourceKey("project", "project", "proj-1", "topics")).toEqual([
      "project",
      "project",
      "detail",
      "proj-1",
      "topics",
    ]);
  });
});
