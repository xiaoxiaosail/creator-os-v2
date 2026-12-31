// 前端合成样例记录工厂（骨架，M0 不被测试引用）。
// 所有产出必须标注 source: "test_fixture"；禁止填入真实个人信息或真实凭据。

export interface SampleSettingsRecord {
  source: "test_fixture";
  seed: number;
  settings: Record<string, unknown>;
}

/**
 * 生成合成设置样例记录（骨架）。
 * TODO(M1): 按冻结 DTO 补全设置项；当前仅为最小样例，字段不得引用尚未冻结的业务模块。
 */
export function makeSampleSettings(seed: number): SampleSettingsRecord {
  return {
    source: "test_fixture",
    seed,
    settings: {
      theme: "system",
    },
  };
}
