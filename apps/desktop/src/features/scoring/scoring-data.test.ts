/**
 * 评分展示层映射测试（W7-01、docs/13、docs/20 §3.1）：状态 / 方式 / 置信度 / 类别文案映射，
 * 未知码回退中性并保留原文案；证据覆盖率缺失返回 null，不填 0。
 */

import { describe, expect, it } from "vitest";
import {
  confidenceDefinition,
  evaluationStatusDefinition,
  formatCoverage,
  modelCategoryLabel,
  modelStatusDefinition,
  scoringMethodDefinition,
  targetTypeLabel,
} from "./scoring-data";

describe("评分状态 / 方式映射", () => {
  it("已完成 / 部分完成 / 失败分别映射到成功 / 警告 / 危险徽标", () => {
    expect(evaluationStatusDefinition("completed").variant).toBe("success");
    expect(evaluationStatusDefinition("partial").variant).toBe("warning");
    expect(evaluationStatusDefinition("failed").variant).toBe("danger");
    expect(evaluationStatusDefinition("pending").label).toBe("待执行");
  });

  it("未知状态码回退中性并保留原文案", () => {
    const definition = evaluationStatusDefinition("unknown_code");
    expect(definition.variant).toBe("neutral");
    expect(definition.label).toBe("unknown_code");
  });

  it("评分方式区分 AI 辅助 / 人工 / 混合", () => {
    expect(scoringMethodDefinition("ai_assisted").label).toBe("AI 辅助");
    expect(scoringMethodDefinition("rubric_manual").label).toBe("人工评分");
    expect(scoringMethodDefinition("hybrid").label).toBe("混合评分");
  });

  it("置信度缺失返回 —，不伪造可信程度", () => {
    expect(confidenceDefinition(null).label).toBe("—");
    expect(confidenceDefinition(undefined).label).toBe("—");
    expect(confidenceDefinition("high").variant).toBe("success");
  });
});

describe("类别 / 对象类型 / 模型状态", () => {
  it("模型类别与对象类型映射中文文案", () => {
    expect(modelCategoryLabel("topic")).toBe("选题评分");
    expect(modelCategoryLabel("video")).toBe("成片评分");
    expect(targetTypeLabel("marketing")).toBe("营销传播");
  });

  it("模型状态映射启用 / 草稿 / 停用 / 归档", () => {
    expect(modelStatusDefinition("enabled").variant).toBe("success");
    expect(modelStatusDefinition("draft").variant).toBe("info");
    expect(modelStatusDefinition("disabled").variant).toBe("neutral");
    expect(modelStatusDefinition("archived").variant).toBe("neutral");
  });
});

describe("证据覆盖率格式化", () => {
  it("0–1 转百分比；缺失 / 非有限值返回 null", () => {
    expect(formatCoverage(0.8)).toBe("80%");
    expect(formatCoverage(0)).toBe("0%");
    expect(formatCoverage(null)).toBeNull();
    expect(formatCoverage(undefined)).toBeNull();
    expect(formatCoverage(Number.NaN)).toBeNull();
  });
});
