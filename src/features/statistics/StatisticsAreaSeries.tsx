import { useMemo } from "react";
import {
  buildAreaPath,
  buildLinePath,
  formatChartTickLabel,
  maxChartValue,
  visibleChartLabelIndexes,
  type ChartDayPoint,
  type ChartSeriesKey,
} from "./chartMath";

const VIEW_W = 320;
const VIEW_H = 120;

type StatisticsAreaSeriesProps = {
  points: ChartDayPoint[];
  range: ChartSeriesKey;
  ariaLabel: string;
  tooltipFor: (point: ChartDayPoint) => string;
  spanLabel?: string | null;
  dense?: boolean;
};

export function StatisticsAreaSeries({
  points,
  range,
  ariaLabel,
  tooltipFor,
  spanLabel = null,
  dense = false,
}: StatisticsAreaSeriesProps) {
  const maxValue = useMemo(() => maxChartValue(points), [points]);
  const labelIndexes = useMemo(
    () => visibleChartLabelIndexes(points, range),
    [points, range],
  );
  const areaPath = useMemo(
    () => buildAreaPath(points, VIEW_W, VIEW_H, maxValue),
    [points, maxValue],
  );
  const linePath = useMemo(
    () => buildLinePath(points, VIEW_W, VIEW_H, maxValue),
    [points, maxValue],
  );

  return (
    <div
      className={
        dense
          ? "statistics-day-chart statistics-day-chart--dense"
          : "statistics-day-chart"
      }
    >
      <div className="statistics-area-chart" aria-label={ariaLabel}>
        <svg
          className="statistics-area-chart__svg"
          viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
          preserveAspectRatio="none"
          role="img"
          aria-hidden="true"
        >
          <path className="statistics-area-chart__area" d={areaPath} />
          <path className="statistics-area-chart__line" d={linePath} fill="none" />
        </svg>
        <ul className="statistics-area-chart__hits">
          {points.map((point) => (
            <li key={point.day} className="statistics-area-chart__hit">
              <span className="statistics-area-chart__hit-target" title={tooltipFor(point)} />
            </li>
          ))}
        </ul>
      </div>
      <div className="statistics-day-axis" aria-hidden="true">
        {points.map((point, index) => (
          <span key={point.day} className="statistics-day-axis__cell">
            {labelIndexes.has(index)
              ? formatChartTickLabel(point.day, range)
              : null}
          </span>
        ))}
      </div>
      {spanLabel ? (
        <p className="statistics-day-chart__span">{spanLabel}</p>
      ) : null}
    </div>
  );
}

type StatisticsSparklineProps = {
  values: number[];
  ariaLabel: string;
};

export function StatisticsSparkline({
  values,
  ariaLabel,
}: StatisticsSparklineProps) {
  const path = useMemo(() => {
    const points: ChartDayPoint[] = values.map((value, index) => ({
      day: String(index),
      value: Math.max(0, value),
      recorded: true,
    }));
    return buildLinePath(points, 72, 24, maxChartValue(points), 2);
  }, [values]);

  if (values.length === 0 || values.every((value) => value <= 0)) {
    return null;
  }

  return (
    <svg
      className="statistics-sparkline"
      viewBox="0 0 72 24"
      width={72}
      height={24}
      aria-label={ariaLabel}
      role="img"
    >
      <path className="statistics-sparkline__line" d={path} fill="none" />
    </svg>
  );
}
