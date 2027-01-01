import { describe, expect, it } from "vitest";
import { createQueryClient } from "./query-client";

describe("createQueryClient 默认约定（M0-F-07）", () => {
  it("仅可重试错误码允许重试，达到上限后不再重试", () => {
    const client = createQueryClient();
    const retry = client.getDefaultOptions().queries?.retry as
      | ((failureCount: number, error: unknown) => boolean)
      | undefined;
    expect(typeof retry).toBe("function");
    expect(retry?.(0, { code: "DB_BUSY" })).toBe(true);
    expect(retry?.(1, { code: "PROVIDER_TIMEOUT" })).toBe(true);
    expect(retry?.(2, { code: "DB_BUSY" })).toBe(false);
  });

  it("不可重试错误码不自动重试", () => {
    const client = createQueryClient();
    const retry = client.getDefaultOptions().queries?.retry as
      | ((failureCount: number, error: unknown) => boolean)
      | undefined;
    expect(retry?.(0, { code: "NOT_FOUND" })).toBe(false);
    expect(retry?.(0, { code: "CONFLICT" })).toBe(false);
  });

  it("变更 mutation 不自动重试", () => {
    const client = createQueryClient();
    expect(client.getDefaultOptions().mutations?.retry).toBe(0);
  });
});
