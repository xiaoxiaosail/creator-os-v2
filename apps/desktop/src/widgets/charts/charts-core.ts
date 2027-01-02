/**
 * 分析线图表组件共享类型与纯函数（W7-07、docs/03 §9.5、docs/20 §2 ChartCard）。
 *
 * 本模块不含业务规则 / IPC / 数据库访问；缺失值（null/undefined）不按 0 参与绘图，
 * 也不伪造数值。图表库选型：当前未引入第三方图表库（依赖锁内无 ECharts/Recharts），
 * 本卡按原生 SVG 实现；如 W0 批准引入图表库，保留 ChartCard / 空状态 / 数据来源脚注约定即可。
 */

import { colors } from "../../shared/ui/tokens";

/** 通用单序列数据点：label 为分类 / 时间标签，value 可为空（缺失不填 0）。 */
export interface ChartDatum {
  label: string;
  value: number | null | undefined;
}

/** 散点图坐标点：x / y 均可为空。 */
export interface ScatterPoint {
  x: number | null | undefined;
  y: number | null | undefined;
  label?: string;
}

/** 图表配色（取自设计令牌，不新增同状态异色）。 */
export const CHART_PALETTE: readonly string[] = [
  colors.primary,
  colors.info,
  colors.success,
  colors.warning,
  colors.danger,
  colors.secondary,
];

/** 取有限数值；null / undefined / NaN / Infinity 一律剔除，不按 0 处理。 */
export function finiteNumbers(values: Array<number | null | undefined>): number[] {
  return values.filter((v): v is number => v != null && Number.isFinite(v));
}

/** 有限数值最大值；无有限值返回 null（由展示层按缺失处理）。 */
export function maxFinite(values: Array<number | null | undefined>): number | null {
  const finite = finiteNumbers(values);
  return finite.length === 0 ? null : Math.max(...finite);
}

/** 有限数值求和；无有限值返回 null。 */
export function sumFinite(values: Array<number | null | undefined>): number | null {
  const finite = finiteNumbers(values);
  return finite.length === 0 ? null : finite.reduce((acc, v) => acc + v, 0);
}

/** 刻度 / 数值格式化：整数原样，非整数保留至多两位小数，不补零伪造精度。 */
export function formatTick(value: number): string {
  if (!Number.isFinite(value)) return "—";
  return Number.isInteger(value) ? String(value) : value.toFixed(2).replace(/0+$/, "").replace(/\.$/, "");
}

/** 按序号循环取色，保证多分类时颜色稳定。 */
export function paletteAt(index: number): string {
  return CHART_PALETTE[index % CHART_PALETTE.length];
}
