/** 缺失值统一展示（docs/20 §3.1：null 显示 —，不显示 0、不编造估算）。 */
export const NULL_DISPLAY = "—";

export function isNullValue(value: unknown): value is null | undefined {
  return value === null || value === undefined;
}
