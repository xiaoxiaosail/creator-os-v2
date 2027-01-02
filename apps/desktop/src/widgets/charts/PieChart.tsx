import { colors } from "../../shared/ui/tokens";
import { formatTick, paletteAt, sumFinite, type ChartDatum } from "./charts-core";

interface PieChartProps {
  data: ChartDatum[];
  ariaLabel: string;
  /** 环形图内径比例（0–1）；默认环形。 */
  donut?: boolean;
  height?: number;
}

const CX = 150;
const CY = 120;
const R = 80;
const INNER_R = 46;

function polar(angleDeg: number, radius: number): { x: number; y: number } {
  const rad = (angleDeg * Math.PI) / 180;
  return { x: CX + radius * Math.cos(rad), y: CY + radius * Math.sin(rad) };
}

function slicePath(startAngle: number, endAngle: number, inner: boolean): string {
  const outerStart = polar(startAngle, R);
  const outerEnd = polar(endAngle, R);
  const largeArc = endAngle - startAngle > 180 ? 1 : 0;
  if (inner) {
    const innerStart = polar(startAngle, INNER_R);
    const innerEnd = polar(endAngle, INNER_R);
    return [
      `M${outerStart.x},${outerStart.y}`,
      `A${R},${R} 0 ${largeArc} 1 ${outerEnd.x},${outerEnd.y}`,
      `L${innerEnd.x},${innerEnd.y}`,
      `A${INNER_R},${INNER_R} 0 ${largeArc} 0 ${innerStart.x},${innerStart.y}`,
      "Z",
    ].join(" ");
  }
  return [
    `M${CX},${CY}`,
    `L${outerStart.x},${outerStart.y}`,
    `A${R},${R} 0 ${largeArc} 1 ${outerEnd.x},${outerEnd.y}`,
    "Z",
  ].join(" ");
}

/**
 * 饼 / 环形图（构成比例，docs/03 §9.5；类别不宜过多）：原生 SVG；负值与缺失值不参与占比。
 */
export function PieChart({ data, ariaLabel, donut = true, height = 220 }: PieChartProps) {
  const total = sumFinite(data.map((d) => d.value));
  const valid = data
    .map((datum, index) => ({ datum, index, value: datum.value != null && Number.isFinite(datum.value) && (datum.value as number) > 0 ? (datum.value as number) : 0 }))
    .filter((entry) => entry.value > 0);

  interface Slice {
    index: number;
    datum: ChartDatum;
    value: number;
    order: number;
    start: number;
    end: number;
    fraction: number;
  }
  const slices: Slice[] = valid.reduce((acc, entry, order) => {
    const fraction = total != null && total > 0 ? entry.value / total : 0;
    const start = acc.length === 0 ? -90 : acc[acc.length - 1].end;
    const end = start + fraction * 360;
    acc.push({ ...entry, order, start, end, fraction });
    return acc;
  }, [] as Slice[]);

  return (
    <svg
      role="img"
      aria-label={ariaLabel}
      viewBox="0 0 600 240"
      style={{ width: "100%", height }}
      preserveAspectRatio="none"
    >
      <title>{ariaLabel}</title>
      {slices.map((slice) => (
        <path key={slice.index} d={slicePath(slice.start, slice.end, donut)} fill={paletteAt(slice.order)} />
      ))}
      <g>
        {slices.map((slice) => {
          const legendY = 40 + slice.order * 28;
          return (
            <g key={slice.index}>
              <rect x={300} y={legendY - 10} width={12} height={12} rx={2} fill={paletteAt(slice.order)} />
              <text x={320} y={legendY} fontSize={12} fill={colors.foreground}>
                {slice.datum.label}
              </text>
              <text x={560} y={legendY} textAnchor="end" fontSize={12} fill={colors.secondary}>
                {`${formatTick(slice.value)}（${Math.round(slice.fraction * 100)}%）`}
              </text>
            </g>
          );
        })}
      </g>
    </svg>
  );
}
