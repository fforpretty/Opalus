import { useMemo, useState } from "react";
import { useT } from "../../i18n";
import type { FocusDayPoint, WritingFocusStats } from "../../services/statistics";
import { formatFocusDuration } from "./StatisticsFocusOverview";

type SeriesKey = "7" | "30" | "90";

type StatisticsFocusChartProps = {
  focus: WritingFocusStats;
};

function seriesFor(focus: WritingFocusStats, key: SeriesKey): FocusDayPoint[] {
  switch (key) {
    case "7":
      return focus.series_7;
    case "30":
      return focus.series_30;
    case "90":
      return focus.series_90;
  }
}

function formatTickLabel(day: string, range: SeriesKey): string {
  const month = day.slice(5, 7);
  const dom = day.slice(8, 10);
  if (range === "90" && dom === "01") {
    return month;
  }
  return `${month}-${dom}`;
}

function visibleLabelIndexes(
  points: FocusDayPoint[],
  range: SeriesKey,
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

export function StatisticsFocusChart({ focus }: StatisticsFocusChartProps) {
  const t = useT();
  const [range, setRange] = useState<SeriesKey>("7");
  const points = seriesFor(focus, range);
  const maxSeconds = useMemo(
    () => Math.max(1, ...points.map((point) => point.active_seconds)),
    [points],
  );
  const labelIndexes = useMemo(
    () => visibleLabelIndexes(points, range),
    [points, range],
  );
  const hasRecorded = points.some((point) => point.recorded);
  const spanLabel =
    points.length > 0
      ? t("statistics.focusChart.span", {
          start: points[0]!.day,
          end: points[points.length - 1]!.day,
        })
      : null;

  return (
    <section className="panel statistics-section">
      <div className="statistics-section__header-row">
        <h3 className="statistics-subsection-title statistics-subsection-title--flush">
          {t("statistics.focusChart.title")}
        </h3>
        <div className="statistics-range-tabs" role="tablist">
          {(["7", "30", "90"] as const).map((key) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={range === key}
              className={
                range === key
                  ? "statistics-range-tabs__btn is-active"
                  : "statistics-range-tabs__btn"
              }
              onClick={() => setRange(key)}
            >
              {key === "7"
                ? t("statistics.focusChart.range7")
                : key === "30"
                  ? t("statistics.focusChart.range30")
                  : t("statistics.focusChart.range90")}
            </button>
          ))}
        </div>
      </div>
      <p className="statistics-quiet">{t("statistics.focusChart.hint")}</p>

      {!hasRecorded ? (
        <p className="statistics-quiet">{t("statistics.focusChart.empty")}</p>
      ) : (
        <div
          className={
            range === "7"
              ? "statistics-day-chart"
              : "statistics-day-chart statistics-day-chart--dense"
          }
        >
          <ul
            className="statistics-day-bars"
            aria-label={t("statistics.focusChart.title")}
          >
            {points.map((point) => {
              const height = point.recorded
                ? Math.max(
                    point.active_seconds > 0 ? 8 : 2,
                    Math.round((point.active_seconds / maxSeconds) * 100),
                  )
                : 2;
              return (
                <li key={point.day} className="statistics-day-bars__item">
                  <div
                    className={
                      point.recorded
                        ? "statistics-day-bars__bar"
                        : "statistics-day-bars__bar statistics-day-bars__bar--empty"
                    }
                    style={{ height: `${height}%` }}
                    title={t("statistics.focusChart.dayTooltip", {
                      day: point.day,
                      duration: formatFocusDuration(point.active_seconds),
                      sessions: String(point.session_count),
                    })}
                  />
                </li>
              );
            })}
          </ul>
          <div className="statistics-day-axis" aria-hidden="true">
            {points.map((point, index) => (
              <span key={point.day} className="statistics-day-axis__cell">
                {labelIndexes.has(index)
                  ? formatTickLabel(point.day, range)
                  : null}
              </span>
            ))}
          </div>
          {spanLabel ? (
            <p className="statistics-day-chart__span">{spanLabel}</p>
          ) : null}
        </div>
      )}
    </section>
  );
}
