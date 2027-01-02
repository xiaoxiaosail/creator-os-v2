/**
 * 预测展示层映射测试（W7-02、docs/14、docs/20）：状态 / 情景 / 版本状态文案映射，
 * 未知码回退中性并保留原文案；数值 / 区间 / 置信度缺失返回 null，不填 0、不伪造概率。
 */

import { describe, expect, it } from "vitest";
import {
  formatConfidence,
  formatInterval,
  formatNumber,
  intervalCoveredLabel,
  modelVersionStatusDefinition,
  predictionStatusDefinition,
  scenarioDefinition,
  targetTypeLabel,
} from "./prediction-data";

describe("预测状态 / 情景映射", () => {
  it("已完成 / 数据不足 / 失败分别映射到成功 / 警告 / 危险徽标", () => {
    expect(predictionStatusDefinition("completed").variant).toBe("success");
    expect(predictionStatusDefinition("insufficient_data").variant).toBe("warning");
    expect(predictionStatusDefinition("failed").variant).toBe("danger");
    expect(predictionStatusDefinition("pending").label).toBe("待执行");
  });

  it("未知状态码回退中性并保留原文案", () => {
    const definition = predictionStatusDefinition("unknown_code");
    expect(definition.variant).toBe("neutral");
    expect(definition.label).toBe("unknown_code");
  });

  it("情景区分基准 / 乐观 / 保守", () => {
    expect(scenarioDefinition("base").label).toBe("基准");
    expect(scenarioDefinition("optimistic").label).toBe("乐观");
    expect(scenarioDefinition("pessimistic").label).toBe("保守");
  });

  it("模型版本状态映射启用 / 草稿 / 停用 / 归档", () => {
    expect(modelVersionStatusDefinition("enabled").variant).toBe("success");
    expect(modelVersionStatusDefinition("draft").variant).toBe("info");
    expect(modelVersionStatusDefinition("disabled").variant).toBe("neutral");
  });

  it("对象类型映射中文文案", () => {
    expect(targetTypeLabel("topic")).toBe("选题");
    expect(targetTypeLabel("storyboard")).toBe("分镜");
  });
});

describe("数值 / 区间 / 置信度格式化", () => {
  it("数值缺失或非有限值返回 null，不填 0", () => {
    expect(formatNumber(86.5)).toBe("86.5");
    expect(formatNumber(null)).toBeNull();
    expect(formatNumber(undefined)).toBeNull();
    expect(formatNumber(Number.NaN)).toBeNull();
  });

  it("区间上下界均缺失返回 null；单侧缺失用 — 补齐", () => {
    expect(formatInterval(100, 200)).toBe("[100 ~ 200]");
    expect(formatInterval(null, null)).toBeNull();
    expect(formatInterval(100, undefined)).toBe("[100 ~ —]");
  });

  it("置信度 / 概率缺失返回 null，由展示层标注未校准，不伪造概率", () => {
    expect(formatConfidence(null)).toBeNull();
    expect(formatConfidence(undefined)).toBeNull();
    expect(formatConfidence(0.8)).toBe("80%");
    expect(formatConfidence(120)).toBe("120");
  });

  it("区间覆盖：true 是 / false 否 / null 无记录", () => {
    expect(intervalCoveredLabel(true)).toBe("是");
    expect(intervalCoveredLabel(false)).toBe("否");
    expect(intervalCoveredLabel(null)).toBeNull();
  });
});
