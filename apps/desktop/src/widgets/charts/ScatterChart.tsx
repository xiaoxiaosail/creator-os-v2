import { colors } from "../../shared/ui/tokens";
import { formatTick, type ScatterPoint } from "./charts-core";

interface ScatterChartProps {
  data: ScatterPoint[];
  ariaLabel: string;
  /** x 轴标签。 */
  xLabel?: string;
  /** y 轴标签。 */
  yLabel?: string;
  height?: number;
}

const VIEW_W = 600;
const VIEW_H = 240;
const PAD = { left: 48, right: 16, top: 16, bottom: 36 };

function finiteExtent(values: Array<number | null | undefined>): { min: number; max: number } | null {
  const finite = values.filter((v): v is number => v != null && Number.isFinite(v));
  if (finite.length === 0) return null;
  return { min: Math.min(...finite), max: Math.max(...finite) };
}

/**
 * 散点图（相关性 / 误差分布，docs/03 §9.5）：原生 SVG；坐标缺失的点不绘制，不补 0。
 */
export function ScatterChart({ data, ariaLabel, xLabel, yLabel, height = 220 }: ScatterChartProps) {
  const plotW = VIEW_W - PAD.left - PAD.right;
  const plotH = VIEW_H - PAD.top - PAD.bottom;
  const xExtent = finiteExtent(data.map((p) => p.x));
  const yExtent = finiteExtent(data.map((p) => p.y));

  const xOf = (x: number): number => {
    if (!xExtent || xExtent.max === xExtent.min) return PAD.left + plotW / 2;
    return PAD.left + ((x - xExtent.min) / (xExtent.max - xExtent.min)) * plotW;
  };
  const yOf = (y: number): number => {
    if (!yExtent || yExtent.max === yExtent.min) return PAD.top + plotH / 2;
    return PAD.top + plotH - ((y - yExtent.min) / (yExtent.max - yExtent.min)) * plotH;
  };

  const plotted = data.filter(
    (p) => p.x != null && Number.isFinite(p.x) && p.y != null && Number.isFinite(p.y),
  );

  return (
    <svg
      role="img"
      aria-label={ariaLabel}
      viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
      style={{ width: "100%", height }}
      preserveAspectRatio="none"
    >
      <title>{ariaLabel}</title>
      <line x1={PAD.left} x2={VIEW_W - PAD.right} y1={PAD.top + plotH} y2={PAD.top + plotH} stroke={colors.borderStrong} />
      <line x1={PAD.left} x2={PAD.left} y1={PAD.top} y2={PAD.top + plotH} stroke={colors.borderStrong} />

      {xExtent ? (
        <text x={PAD.left} y={VIEW_H - 12} fontSize={11} fill={colors.mutedForeground}>
          {`${xLabel ?? "x"}: ${formatTick(xExtent.min)}`}
        </text>
      ) : null}
      {xExtent ? (
        <text x={VIEW_W - PAD.right} y={VIEW_H - 12} textAnchor="end" fontSize={11} fill={colors.mutedForeground}>
          {formatTick(xExtent.max)}
        </text>
      ) : null}
      {yExtent ? (
        <text x={PAD.left - 8} y={PAD.top + 4} textAnchor="end" fontSize={11} fill={colors.mutedForeground}>
          {`${yLabel ?? "y"}: ${formatTick(yExtent.max)}`}
        </text>
      ) : null}

      {plotted.map((point, index) => (
        <g key={index}>
          <circle cx={xOf(point.x as number)} cy={yOf(point.y as number)} r={5} fill={colors.primary} fillOpacity={0.75} />
          {point.label ? (
            <text x={xOf(point.x as number)} y={yOf(point.y as number) - 10} textAnchor="middle" fontSize={11} fill={colors.foreground}>
              {point.label}
            </text>
          ) : null}
        </g>
      ))}
    </svg>
  );
}
