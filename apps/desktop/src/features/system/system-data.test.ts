import { describe, expect, it } from "vitest";
import {
  backupScopeLabel,
  backupStatusMeta,
  formatSize,
  healthItemLabel,
  healthStatusMeta,
  operationStatusMeta,
  storageStatusMeta,
  storageTypeLabel,
} from "./system-data";

describe("system-data 展示映射（W4-08）", () => {
  it("存储类型与状态：已知值映射，未知/空值回退中性并保留原文案", () => {
    expect(storageTypeLabel("local")).toBe("本地");
    expect(storageTypeLabel("nas")).toBe("NAS");
    expect(storageTypeLabel(null)).toBe("—");
    expect(storageStatusMeta("online").badge).toBe("storage_online");
    expect(storageStatusMeta("offline").label).toBe("离线");
  });

  it("健康状态：五项标识文案与级别映射", () => {
    expect(healthStatusMeta("healthy").tone).toBe("success");
    expect(healthStatusMeta("unreachable").tone).toBe("danger");
    expect(healthStatusMeta("disabled").label).toBe("未启用");
    expect(healthItemLabel("db")).toBe("数据库");
    expect(healthItemLabel("mcp")).toBe("MCP 服务");
  });

  it("备份状态与范围：已知值映射，空值回退 —", () => {
    expect(backupStatusMeta("verified").tone).toBe("success");
    expect(backupStatusMeta("failed").tone).toBe("danger");
    expect(backupScopeLabel("database_only")).toBe("仅数据库");
    expect(backupScopeLabel(null)).toBe("—");
  });

  it("操作审计结果：成功/失败/中性映射", () => {
    expect(operationStatusMeta("success").tone).toBe("success");
    expect(operationStatusMeta("failed").tone).toBe("danger");
    expect(operationStatusMeta(undefined).label).toBe("—");
  });

  it("字节大小格式化：空值展示 —，小值 B，大值按单位换算", () => {
    expect(formatSize(null)).toBe("—");
    expect(formatSize(512)).toBe("512 B");
    expect(formatSize(2048)).toBe("2.0 KB");
  });
});
