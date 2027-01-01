import { describe, expect, it } from "vitest";
import {
  ERROR_CATALOG,
  RETRYABLE_ERROR_CODES,
  describeError,
  isRetryableCode,
  normalizeAppError,
} from "./errors";

describe("错误目录（对齐 Rust ErrorCode::ALL，35 个不重不漏）", () => {
  const codes = Object.keys(ERROR_CATALOG);

  it("目录共 35 个错误码", () => {
    expect(codes).toHaveLength(35);
  });

  it("全部为 UPPER_SNAKE_CASE", () => {
    for (const code of codes) {
      expect(code).toMatch(/^[A-Z][A-Z0-9_]*$/);
    }
  });

  it("可重试错误码恰好为 DB_BUSY / PROVIDER_TIMEOUT / PROVIDER_RATE_LIMITED", () => {
    expect([...RETRYABLE_ERROR_CODES].sort()).toEqual([
      "DB_BUSY",
      "PROVIDER_RATE_LIMITED",
      "PROVIDER_TIMEOUT",
    ]);
    for (const code of codes) {
      expect(isRetryableCode(code)).toBe(RETRYABLE_ERROR_CODES.has(code));
    }
  });
});

describe("normalizeAppError 信封归一化", () => {
  it("已是信封：保留 code/message/trace_id/details", () => {
    const error = normalizeAppError({
      code: "NOT_FOUND",
      message: "对象不存在",
      trace_id: "trace-1",
      details: { id: "x" },
    });
    expect(error).toEqual({
      code: "NOT_FOUND",
      message: "对象不存在",
      trace_id: "trace-1",
      details: { id: "x" },
    });
  });

  it("信封缺 code 归为 INTERNAL_ERROR", () => {
    const error = normalizeAppError({ message: "?", trace_id: "t" });
    expect(error.code).toBe("INTERNAL_ERROR");
  });

  it("非信封（Error / 字符串）只返回安全内部错误，不透传原始消息与堆栈", () => {
    const fromError = normalizeAppError(new Error("SQLITE_PATH=/secret/stack"));
    expect(fromError.code).toBe("INTERNAL_ERROR");
    expect(fromError.message).not.toContain("SQLITE");
    expect(fromError.message).not.toContain("/secret");
    expect(normalizeAppError("boom").code).toBe("INTERNAL_ERROR");
  });
});

describe("describeError 兜底文案", () => {
  it("优先信封 message", () => {
    expect(describeError({ code: "NOT_FOUND", message: "自定义提示" })).toBe("自定义提示");
  });

  it("message 为空时回退目录兜底文案", () => {
    expect(describeError({ code: "DB_BUSY", message: "" })).toBe("数据库繁忙，请稍后重试");
  });

  it("未知码回退通用文案", () => {
    expect(describeError({ code: "UNKNOWN_CODE", message: "" })).toBe("操作失败，请稍后重试");
  });
});
