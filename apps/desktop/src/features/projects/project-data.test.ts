import { describe, expect, it } from "vitest";
import {
  buildCreatePayload,
  EMPTY_WIZARD_FORM,
  projectStatusLabel,
  stageTitle,
  validateStep1,
  validateStep2,
  PROJECT_NAME_MAX,
} from "./project-data";

describe("项目向导校验（W4-05）", () => {
  it("第一步：空表单必填项全部报错", () => {
    const errors = validateStep1(EMPTY_WIZARD_FORM);
    expect(errors.projectName).toBeTruthy();
    expect(errors.accountId).toBeTruthy();
    expect(errors.platformId).toBeTruthy();
  });

  it("第一步：名称超长报错；合法表单通过", () => {
    const longName = "字".repeat(PROJECT_NAME_MAX + 1);
    const invalid = validateStep1({ ...EMPTY_WIZARD_FORM, projectName: longName });
    expect(invalid.projectName).toBeTruthy();

    const valid = validateStep1({
      ...EMPTY_WIZARD_FORM,
      projectName: "秋季新品短视频",
      accountId: "a-1",
      platformId: "pl-1",
    });
    expect(valid).toEqual({});
  });

  it("第二步：可选字段为空通过；日期格式错误、长度超限报错", () => {
    expect(validateStep2(EMPTY_WIZARD_FORM)).toEqual({});

    const badDate = validateStep2({ ...EMPTY_WIZARD_FORM, plannedPublishAt: "2027/01/01" });
    expect(badDate.plannedPublishAt).toBeTruthy();

    const longAudience = validateStep2({ ...EMPTY_WIZARD_FORM, targetAudience: "受众".repeat(501) });
    expect(longAudience.targetAudience).toBeTruthy();
  });

  it("提交载荷：空白可选字段归一为 null，文本裁剪空白", () => {
    const payload = buildCreatePayload({
      ...EMPTY_WIZARD_FORM,
      projectName: "  测试项目  ",
      accountId: "a-1",
      platformId: "pl-1",
      contentType: "  短视频  ",
      targetAudience: "   ",
    });
    expect(payload.project_name).toBe("测试项目");
    expect(payload.content_type).toBe("短视频");
    expect(payload.target_audience).toBeNull();
    expect(payload.description).toBeNull();
    expect(payload.primary_goal).toBeNull();
    expect(payload.planned_publish_at).toBeNull();
  });

  it("状态 / 阶段文案回退：未登记码回退原值", () => {
    expect(projectStatusLabel("published")).toBe("已发布");
    expect(projectStatusLabel("unknown_status")).toBe("unknown_status");
    expect(stageTitle("script")).toBe("文案");
    expect(stageTitle("unknown-stage")).toBe("unknown-stage");
  });
});
