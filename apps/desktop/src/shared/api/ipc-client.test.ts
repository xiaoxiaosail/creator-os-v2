import { describe, expect, it, vi } from "vitest";
import { invokeCommand, type IpcResult } from "./ipc-client";

describe("invokeCommand 统一封装（M0-N-03）", () => {
  it("命令成功返回 Ok，携带返回载荷", async () => {
    const result = await invokeCommand(async () => ({ message: "pong" }));
    expect(result.ok).toBe(true);
    if (result.ok) expect(result.data).toEqual({ message: "pong" });
  });

  it("命令抛出错位信封：归一化为 Err，保留错误码与 trace_id", async () => {
    const result: IpcResult<unknown> = await invokeCommand(() =>
      Promise.reject({ code: "NOT_FOUND", message: "对象不存在", trace_id: "trace-9" }),
    );
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.error.code).toBe("NOT_FOUND");
      expect(result.error.trace_id).toBe("trace-9");
    }
  });

  it("命令抛出普通 Error：归一化为安全 INTERNAL_ERROR，不透传堆栈", async () => {
    const result = await invokeCommand(() => Promise.reject(new Error("stack: /secret/x")));
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.error.code).toBe("INTERNAL_ERROR");
      expect(JSON.stringify(result.error)).not.toContain("/secret");
    }
  });

  it("封装层永不抛出异常：失败一律为 Err", async () => {
    const result = await invokeCommand(() => {
      throw new Error("sync throw");
    });
    expect(result.ok).toBe(false);
  });

  it("达到耗时阈值仅记录 warn 日志，不判失败、不取消（M0-F-04）", async () => {
    const logElapsed = vi.fn();
    const result = await invokeCommand(async () => ({ ok: 1 }), {
      warnSlowAfterMs: 0,
      logElapsed,
    });
    expect(result.ok).toBe(true);
    expect(logElapsed).toHaveBeenCalledTimes(1);
    expect(typeof logElapsed.mock.calls[0][0]).toBe("number");
  });

  it("未达阈值不记录耗时日志", async () => {
    const logElapsed = vi.fn();
    await invokeCommand(async () => 1, { warnSlowAfterMs: Number.MAX_SAFE_INTEGER, logElapsed });
    expect(logElapsed).not.toHaveBeenCalled();
  });
});
