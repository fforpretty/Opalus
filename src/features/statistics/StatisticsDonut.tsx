import { useMemo } from "react";
import { useT } from "../../i18n";
import {
  buildDonutArcs,
  describeDonutArc,
  type DonutSlice,
} from "./chartMath";

const SIZE = 132;
const CX = SIZE / 2;
const CY = SIZE / 2;
const OUTER = 52;
const INNER = 32;

type StatisticsDonutProps = {
  slices: DonutSlice[];
  ariaLabel: string;
  emptyLabel: string;
};

export function StatisticsDonut({
  slices,
  ariaLabel,
  emptyLabel,
}: StatisticsDonutProps) {
  const t = useT();
  const arcs = useMemo(() => buildDonutArcs(slices), [slices]);
  const total = useMemo(
    () => slices.reduce((sum, slice) => sum + Math.max(0, slice.value), 0),
    [slices],
  );

  if (total <= 0 || arcs.length === 0) {
    return <p className="statistics-quiet">{emptyLabel}</p>;
  }

  return (
    <div className="statistics-donut" aria-label={ariaLabel}>
      <div className="statistics-donut__chart">
        <svg
          className="statistics-donut__svg"
          width={SIZE}
          height={SIZE}
          viewBox={`0 0 ${SIZE} ${SIZE}`}
          role="img"
          aria-hidden="true"
        >
          {arcs.map((arc) => (
            <path
              key={arc.id}
              className={`statistics-donut__slice statistics-donut__slice--${arc.tone}`}
              d={describeDonutArc(
                CX,
                CY,
                OUTER,
                INNER,
                arc.startAngle,
                arc.endAngle,
              )}
            >
              <title>
                {arc.label}: {arc.value} ({arc.percent}%)
              </title>
            </path>
          ))}
        </svg>
        <div className="statistics-donut__center">
          <span className="statistics-donut__total">{total}</span>
          <span className="statistics-donut__total-label">
            {t("statistics.donut.total")}
          </span>
        </div>
      </div>
      <ul className="statistics-donut__legend">
        {arcs.map((arc) => (
          <li key={arc.id} className="statistics-donut__legend-item">
            <span
              className={`statistics-donut__swatch statistics-donut__swatch--${arc.tone}`}
              aria-hidden="true"
            />
            <span className="statistics-donut__legend-label">{arc.label}</span>
            <span className="statistics-donut__legend-value">
              {arc.value}
              <span className="statistics-donut__legend-pct">
                {" "}
                ({arc.percent}%)
              </span>
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
