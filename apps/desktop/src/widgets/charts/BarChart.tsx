import { colors } from "../../shared/ui/tokens";
import { formatTick, maxFinite, paletteAt, type ChartDatum } from "./charts-core";

interface BarChartProps {
  data: ChartDatum[];
  /** 图表标题（用于无障碍名称）。 */
  ariaLabel: string;
  /** 单位，展示在数值标签旁。 */
  unit?: string;
  height?: number;
}

const VIEW_W = 600;
const VIEW_H = 240;
const PAD = { left: 44, right: 12, top: 16, bottom: 34 };

/**
 * 柱状图（类别比较，docs/03 §9.5）：原生 SVG；缺失值不画成 0，柱体留空并标注 —。
 */
export function BarChart({ data, ariaLabel, unit, height = 220 }: BarChartProps) {
  const plotW = VIEW_W - PAD.left - PAD.right;
  const plotH = VIEW_H - PAD.top - PAD.bottom;
  const max = maxFinite(data.map((d) => d.value));
  const scaleTop = max != null && max > 0 ? max : 1;
  const band = data.length === 0 ? 0 : plotW / data.length;
  const barW = Math.min(48, band * 0.6);

  const yTicks = [0, 0.25, 0.5, 0.75, 1].map((ratio) => ({
    ratio,
    value: scaleTop * ratio,
  }));

  return (
    <svg
      role="img"
      aria-label={ariaLabel}
      viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
      style={{ width: "100%", height }}
      preserveAspectRatio="none"
    >
      <title>{ariaLabel}</title>
      {yTicks.map((tick) => {
        const y = PAD.top + plotH * (1 - tick.ratio);
        return (
          <g key={tick.ratio}>
            <line
              x1={PAD.left}
              x2={VIEW_W - PAD.right}
              y1={y}
              y2={y}
              stroke={colors.border}
              strokeDasharray={tick.ratio === 0 ? undefined : "3 3"}
            />
            <text x={PAD.left - 8} y={y + 4} textAnchor="end" fontSize={11} fill={colors.mutedForeground}>
              {formatTick(tick.value)}
            </text>
          </g>
        );
      })}

      {data.map((datum, index) => {
        const x = PAD.left + band * index + (band - barW) / 2;
        const finite = datum.value != null && Number.isFinite(datum.value);
        const barH = finite ? (datum.value as number / scaleTop) * plotH : 0;
        const y = PAD.top + plotH - barH;
        return (
          <g key={datum.label}>
            {finite ? (
              <rect x={x} y={y} width={barW} height={barH} rx={4} fill={paletteAt(index)} />
            ) : null}
            <text
              x={x + barW / 2}
              y={finite ? y - 6 : PAD.top + 12}
              textAnchor="middle"
              fontSize={11}
              fill={colors.foreground}
            >
              {finite ? `${formatTick(datum.value as number)}${unit ?? ""}` : "—"}
            </text>
            <text
              x={PAD.left + band * index + band / 2}
              y={VIEW_H - 12}
              textAnchor="middle"
              fontSize={11}
              fill={colors.secondary}
            >
              {datum.label}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
