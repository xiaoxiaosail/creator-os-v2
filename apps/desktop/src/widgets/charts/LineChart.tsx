import { colors } from "../../shared/ui/tokens";
import { formatTick, maxFinite, type ChartDatum } from "./charts-core";

interface LineChartProps {
  data: ChartDatum[];
  ariaLabel: string;
  unit?: string;
  height?: number;
}

const VIEW_W = 600;
const VIEW_H = 240;
const PAD = { left: 44, right: 16, top: 16, bottom: 34 };

interface Point {
  index: number;
  x: number;
  y: number;
  label: string;
  value: number;
}

/**
 * 折线 / 时间序列图（趋势变化，docs/03 §9.5）：原生 SVG；缺失值断开折线，不按 0 连线。
 */
export function LineChart({ data, ariaLabel, unit, height = 220 }: LineChartProps) {
  const plotW = VIEW_W - PAD.left - PAD.right;
  const plotH = VIEW_H - PAD.top - PAD.bottom;
  const max = maxFinite(data.map((d) => d.value));
  const scaleTop = max != null && max > 0 ? max : 1;
  const band = data.length <= 1 ? 0 : plotW / (data.length - 1);

  const points: Point[] = data.map((datum, index) => {
    const finite = datum.value != null && Number.isFinite(datum.value);
    const x = PAD.left + band * index;
    const y = finite ? PAD.top + plotH - ((datum.value as number) / scaleTop) * plotH : 0;
    return { index, x, y, label: datum.label, value: datum.value as number };
  });

  const finitePoints = points.filter((p) => data[p.index].value != null && Number.isFinite(data[p.index].value as number));

  // 按连续有限段拆分折线，缺失点之间断开。
  const segments: Point[][] = points.reduce((acc, point) => {
    const datum = data[point.index];
    const finite = datum.value != null && Number.isFinite(datum.value as number);
    const last = acc[acc.length - 1];
    if (finite) {
      if (last && last.length > 0) {
        last.push(point);
      } else {
        acc.push([point]);
      }
    } else if (last && last.length > 0) {
      acc.push([]);
    }
    return acc;
  }, [] as Point[][]);

  const yTicks = [0, 0.25, 0.5, 0.75, 1].map((ratio) => ({ ratio, value: scaleTop * ratio }));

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
            <line x1={PAD.left} x2={VIEW_W - PAD.right} y1={y} y2={y} stroke={colors.border} strokeDasharray={tick.ratio === 0 ? undefined : "3 3"} />
            <text x={PAD.left - 8} y={y + 4} textAnchor="end" fontSize={11} fill={colors.mutedForeground}>
              {formatTick(tick.value)}
            </text>
          </g>
        );
      })}

      {segments.filter((segment) => segment.length > 0).map((segment, segIndex) => {
        const d = segment
          .map((p, i) => `${i === 0 ? "M" : "L"}${p.x},${p.y}`)
          .join(" ");
        return <path key={segIndex} d={d} fill="none" stroke={colors.primary} strokeWidth={2} />;
      })}

      {finitePoints.map((point) => (
        <g key={point.index}>
          <circle cx={point.x} cy={point.y} r={4} fill={colors.primary} />
          <text x={point.x} y={point.y - 10} textAnchor="middle" fontSize={11} fill={colors.foreground}>
            {`${formatTick(point.value)}${unit ?? ""}`}
          </text>
        </g>
      ))}

      {points
        .filter((point) => data[point.index].value == null || !Number.isFinite(data[point.index].value as number))
        .map((point) => (
          <text key={point.index} x={point.x} y={PAD.top + 12} textAnchor="middle" fontSize={11} fill={colors.mutedForeground}>
            —
          </text>
        ))}

      {points.map((point) => (
        <text
          key={point.index}
          x={point.x}
          y={VIEW_H - 12}
          textAnchor="middle"
          fontSize={11}
          fill={colors.secondary}
        >
          {point.label}
        </text>
      ))}
    </svg>
  );
}
