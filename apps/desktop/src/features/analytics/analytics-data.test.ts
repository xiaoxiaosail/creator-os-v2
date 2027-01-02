/**
 * 运营分析展示层映射测试（W7-03、docs/03 §5.8、docs/17 §5.4、docs/20）：
 * 状态 / 来源类型映射、分组聚合、缺失值与缺失日期处理；不填 0、不伪造趋势点。
 */

import { describe, expect, it } from "vitest";
import {
  collectionStatusDefinition,
  formatCount,
  groupRecordsByAccount,
  groupRecordsByPlatform,
  groupRecordsByStatus,
  platformOptions,
  publishStatusDefinition,
  recordsByDay,
  sourceTypeLabel,
  type PublishRecordDto,
} from "./analytics-data";

const NOW = "2027-01-02T08:00:00Z";

function makeRecord(overrides: Partial<PublishRecordDto> = {}): PublishRecordDto {
  return {
    id: "r1",
    project_id: "p1",
    platform_id: "douyin",
    creator_account_id: "acc-1",
    title: "记录一",
    caption: null,
    cover_asset_id: null,
    published_at: NOW,
    platform_content_id: null,
    content_url: null,
    publish_status: "published",
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

describe("状态 / 来源类型映射", () => {
  it("发布状态映射草稿 / 已发布 / 已归档", () => {
    expect(publishStatusDefinition("draft").variant).toBe("info");
    expect(publishStatusDefinition("published").variant).toBe("success");
    expect(publishStatusDefinition("archived").variant).toBe("neutral");
  });

  it("采集状态映射待采集 / 已采集 / 失败", () => {
    expect(collectionStatusDefinition("pending").variant).toBe("warning");
    expect(collectionStatusDefinition("collected").variant).toBe("success");
    expect(collectionStatusDefinition("failed").variant).toBe("danger");
  });

  it("未知状态码回退中性并保留原文案", () => {
    expect(publishStatusDefinition("mystery").variant).toBe("neutral");
    expect(publishStatusDefinition("mystery").label).toBe("mystery");
  });

  it("来源类型映射中文文案，未知码保留原文", () => {
    expect(sourceTypeLabel("manual_entry")).toBe("人工录入");
    expect(sourceTypeLabel("platform_import")).toBe("平台导入");
    expect(sourceTypeLabel("weird_source")).toBe("weird_source");
  });
});

describe("分组聚合", () => {
  const records = [
    makeRecord({ id: "r1", platform_id: "douyin", creator_account_id: "acc-1", publish_status: "published" }),
    makeRecord({ id: "r2", platform_id: "douyin", creator_account_id: "acc-2", publish_status: "draft" }),
    makeRecord({ id: "r3", platform_id: "bilibili", creator_account_id: "acc-2", publish_status: "archived" }),
  ];

  it("按平台计数", () => {
    const buckets = groupRecordsByPlatform(records);
    const douyin = buckets.find((b) => b.label === "douyin");
    const bili = buckets.find((b) => b.label === "bilibili");
    expect(douyin?.value).toBe(2);
    expect(bili?.value).toBe(1);
  });

  it("按状态计数", () => {
    const buckets = groupRecordsByStatus(records);
    expect(buckets.find((b) => b.label === "published")?.value).toBe(1);
    expect(buckets.find((b) => b.label === "draft")?.value).toBe(1);
    expect(buckets.find((b) => b.label === "archived")?.value).toBe(1);
  });

  it("按账号计数，缺失账号归入未归属", () => {
    const buckets = groupRecordsByAccount([
      ...records,
      makeRecord({ id: "r4", creator_account_id: null as unknown as string }),
    ]);
    expect(buckets.find((b) => b.accountId === "acc-1")?.count).toBe(1);
    expect(buckets.find((b) => b.accountId === "未归属账号")?.count).toBe(1);
  });

  it("平台选项去重", () => {
    const opts = platformOptions(records);
    expect(opts.map((o) => o.value).sort()).toEqual(["bilibili", "douyin"]);
  });
});

describe("缺失值与日期处理", () => {
  it("计数缺失 / 非有限值返回 null，不填 0", () => {
    expect(formatCount(null)).toBeNull();
    expect(formatCount(undefined)).toBeNull();
    expect(formatCount(Number.NaN)).toBeNull();
    expect(formatCount(42)).toBe("42");
  });

  it("发布日期缺失不计入趋势，不伪造趋势点", () => {
    const buckets = recordsByDay([
      makeRecord({ id: "r1", published_at: "2027-01-01T10:00:00Z" }),
      makeRecord({ id: "r2", published_at: null }),
      makeRecord({ id: "r3", published_at: "2027-01-02T09:00:00Z" }),
    ]);
    expect(buckets.map((b) => b.label)).toEqual(["2027-01-01", "2027-01-02"]);
  });

  it("空记录返回空分组", () => {
    expect(groupRecordsByPlatform([])).toEqual([]);
    expect(recordsByDay([])).toEqual([]);
  });
});
