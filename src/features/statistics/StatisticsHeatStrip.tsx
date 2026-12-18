import { useMemo } from "react";
import {
  clamp01,
  formatChartTickLabel,
  maxChartValue,
  visibleChartLabelIndexes,
  type ChartDayPoint,
  type ChartSeriesKey,
} from "./chartMath";

type StatisticsHeatStripProps = {
  points: ChartDayPoint[];
  range: ChartSeriesKey;
  ariaLabel: string;
  tooltipFor: (point: ChartDayPoint) => string;
  spanLabel?: string | null;
};

export function StatisticsHeatStrip({
  points,
  range,
  ariaLabel,
  tooltipFor,
  spanLabel = null,
}: StatisticsHeatStripProps) {
  const maxValue = useMemo(() => maxChartValue(points), [points]);
  const labelIndexes = useMemo(
    () => visibleChartLabelIndexes(points, range),
    [points, range],
  );

  return (
    <div
      className={
        range === "7"
          ? "statistics-day-chart"
          : "statistics-day-chart statistics-day-chart--dense"
      }
    >
      <ul className="statistics-heat-strip" aria-label={ariaLabel}>
        {points.map((point) => {
          const intensity = point.recorded
            ? clamp01(point.value / maxValue)
            : 0;
          const mix = Math.round(18 + intensity * 82);
          return (
            <li key={point.day} className="statistics-heat-strip__item">
              <div
                className={
                  point.recorded && point.value > 0
                    ? "statistics-heat-strip__cell"
                    : "statistics-heat-strip__cell statistics-heat-strip__cell--empty"
                }
                style={
                  point.recorded && point.value > 0
                    ? {
                        background: `color-mix(in srgb, var(--color-cta) ${mix}%, var(--color-border))`,
                      }
                    : undefined
                }
                title={tooltipFor(point)}
              />
            </li>
          );
        })}
      </ul>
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
