export type ChartSeriesKey = "7" | "30" | "90";

export type ChartDayPoint = {
  day: string;
  value: number;
  recorded: boolean;
};

export function formatChartTickLabel(
  day: string,
  range: ChartSeriesKey,
): string {
  const month = day.slice(5, 7);
  const dom = day.slice(8, 10);
  if (range === "90" && dom === "01") {
    return month;
  }
  return `${month}-${dom}`;
}

/** Which day columns get a visible axis label. */
export function visibleChartLabelIndexes(
  points: readonly { day: string }[],
  range: ChartSeriesKey,
): Set<number> {
  const total = points.length;
  const chosen = new Set<number>();
  if (total === 0) {
    return chosen;
  }
  chosen.add(0);
  if (total === 1) {
    return chosen;
  }
  chosen.add(total - 1);

  if (range === "7") {
    for (let i = 1; i < total - 1; i += 1) {
      chosen.add(i);
    }
    return chosen;
  }

  if (range === "30") {
    for (let i = 5; i < total - 1; i += 5) {
      chosen.add(i);
    }
  } else {
    for (let i = 1; i < total - 1; i += 1) {
      if (points[i]!.day.endsWith("-01")) {
        chosen.add(i);
      }
    }
    if (chosen.size < 4) {
      chosen.add(Math.floor((total - 1) / 3));
      chosen.add(Math.floor(((total - 1) * 2) / 3));
    }
  }

  const minGap = range === "90" ? 8 : 4;
  const sorted = [...chosen].sort((a, b) => a - b);
  const kept: number[] = [];
  for (const index of sorted) {
    const prev = kept[kept.length - 1];
    const isEnd = index === total - 1;
    if (prev === undefined || index - prev >= minGap) {
      kept.push(index);
    } else if (isEnd) {
      kept[kept.length - 1] = index;
    }
  }
  return new Set(kept);
}

export function maxChartValue(
  points: readonly ChartDayPoint[],
  fallback = 1,
): number {
  let max = 0;
  for (const point of points) {
    if (point.value > max) {
      max = point.value;
    }
  }
  return Math.max(fallback, max);
}

export function clamp01(value: number): number {
  if (!Number.isFinite(value)) {
    return 0;
  }
  if (value <= 0) {
    return 0;
  }
  if (value >= 1) {
    return 1;
  }
  return value;
}

type PointXY = { x: number; y: number };

function seriesPoints(
  points: readonly ChartDayPoint[],
  width: number,
  height: number,
  maxValue: number,
  padY: number,
): PointXY[] {
  const n = points.length;
  if (n === 0) {
    return [];
  }
  const usableHeight = Math.max(1, height - padY * 2);
  const step = n === 1 ? 0 : width / (n - 1);
  return points.map((point, index) => {
    const ratio = clamp01(point.value / maxValue);
    return {
      x: n === 1 ? width / 2 : index * step,
      y: padY + usableHeight * (1 - ratio),
    };
  });
}

/** Closed area path from baseline up through the series. */
export function buildAreaPath(
  points: readonly ChartDayPoint[],
  width: number,
  height: number,
  maxValue: number,
  padY = 4,
): string {
  const coords = seriesPoints(points, width, height, maxValue, padY);
  if (coords.length === 0) {
    return "";
  }
  const baseline = height - padY;
  const first = coords[0]!;
  const last = coords[coords.length - 1]!;
  let d = `M ${first.x.toFixed(2)} ${baseline.toFixed(2)}`;
  for (const point of coords) {
    d += ` L ${point.x.toFixed(2)} ${point.y.toFixed(2)}`;
  }
  d += ` L ${last.x.toFixed(2)} ${baseline.toFixed(2)} Z`;
  return d;
}

/** Open polyline through the series. */
export function buildLinePath(
  points: readonly ChartDayPoint[],
  width: number,
  height: number,
  maxValue: number,
  padY = 4,
): string {
  const coords = seriesPoints(points, width, height, maxValue, padY);
  if (coords.length === 0) {
    return "";
  }
  return coords
    .map((point, index) => {
      const cmd = index === 0 ? "M" : "L";
      return `${cmd} ${point.x.toFixed(2)} ${point.y.toFixed(2)}`;
    })
    .join(" ");
}

/** Compact sparkline polyline (no area fill). */
export function buildSparklinePath(
  values: readonly number[],
  width: number,
  height: number,
  padY = 2,
): string {
  const points: ChartDayPoint[] = values.map((value, index) => ({
    day: String(index),
    value: Math.max(0, value),
    recorded: true,
  }));
  return buildLinePath(points, width, height, maxChartValue(points), padY);
}

export type DonutSlice = {
  id: string;
  label: string;
  value: number;
  /** CSS custom property or color token class suffix */
  tone: "a" | "b" | "c" | "d" | "e";
};

export type DonutArc = DonutSlice & {
  startAngle: number;
  endAngle: number;
  percent: number;
};

function polarToCartesian(
  cx: number,
  cy: number,
  radius: number,
  angleDeg: number,
): { x: number; y: number } {
  const rad = ((angleDeg - 90) * Math.PI) / 180;
  return {
    x: cx + radius * Math.cos(rad),
    y: cy + radius * Math.sin(rad),
  };
}

export function describeDonutArc(
  cx: number,
  cy: number,
  radius: number,
  innerRadius: number,
  startAngle: number,
  endAngle: number,
): string {
  const sweep = endAngle - startAngle;
  if (sweep <= 0) {
    return "";
  }
  // Full circle: SVG arc cannot draw a full 360° in one sweep.
  const cappedEnd = sweep >= 359.999 ? startAngle + 359.999 : endAngle;
  const outerStart = polarToCartesian(cx, cy, radius, startAngle);
  const outerEnd = polarToCartesian(cx, cy, radius, cappedEnd);
  const innerEnd = polarToCartesian(cx, cy, innerRadius, cappedEnd);
  const innerStart = polarToCartesian(cx, cy, innerRadius, startAngle);
  const largeArc = cappedEnd - startAngle > 180 ? 1 : 0;
  return [
    `M ${outerStart.x.toFixed(3)} ${outerStart.y.toFixed(3)}`,
    `A ${radius} ${radius} 0 ${largeArc} 1 ${outerEnd.x.toFixed(3)} ${outerEnd.y.toFixed(3)}`,
    `L ${innerEnd.x.toFixed(3)} ${innerEnd.y.toFixed(3)}`,
    `A ${innerRadius} ${innerRadius} 0 ${largeArc} 0 ${innerStart.x.toFixed(3)} ${innerStart.y.toFixed(3)}`,
    "Z",
  ].join(" ");
}

export function buildDonutArcs(slices: readonly DonutSlice[]): DonutArc[] {
  const positive = slices.filter((slice) => slice.value > 0);
  const total = positive.reduce((sum, slice) => sum + slice.value, 0);
  if (total <= 0) {
    return [];
  }
  let angle = 0;
  return positive.map((slice) => {
    const portion = slice.value / total;
    const sweep = portion * 360;
    const startAngle = angle;
    const endAngle = angle + sweep;
    angle = endAngle;
    return {
      ...slice,
      startAngle,
      endAngle,
      percent: Math.round(portion * 1000) / 10,
    };
  });
}
