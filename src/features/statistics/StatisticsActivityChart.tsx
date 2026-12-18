import { useMemo, useState } from "react";
import { useT, type MessageKey } from "../../i18n";
import type {
  WritingActivityStats,
  WritingDayPoint,
} from "../../services/statistics";
import type { ChartSeriesKey } from "./chartMath";
import { StatisticsAreaSeries } from "./StatisticsAreaSeries";
import { StatisticsRangeTabs } from "./StatisticsRangeTabs";

type StatisticsActivityChartProps = {
  activity: WritingActivityStats;
};

const RANGE_LABELS: Record<ChartSeriesKey, MessageKey> = {
  "7": "statistics.activityChart.range7",
  "30": "statistics.activityChart.range30",
  "90": "statistics.activityChart.range90",
};

function seriesFor(
  activity: WritingActivityStats,
  key: ChartSeriesKey,
): WritingDayPoint[] {
  switch (key) {
    case "7":
      return activity.series_7;
    case "30":
      return activity.series_30;
    case "90":
      return activity.series_90;
  }
}

export function StatisticsActivityChart({
  activity,
}: StatisticsActivityChartProps) {
  const t = useT();
  const [range, setRange] = useState<ChartSeriesKey>("7");
  const points = seriesFor(activity, range);
  const chartPoints = useMemo(
    () =>
      points.map((point) => ({
        day: point.day,
        value: point.chars_added,
        recorded: point.recorded,
      })),
    [points],
  );
  const hasRecorded = points.some((point) => point.recorded);
  const spanLabel =
    points.length > 0
      ? t("statistics.activityChart.span", {
          start: points[0]!.day,
          end: points[points.length - 1]!.day,
        })
      : null;

  return (
    <section className="panel statistics-section">
      <div className="statistics-section__header-row">
        <h3 className="statistics-subsection-title statistics-subsection-title--flush">
          {t("statistics.activityChart.title")}
        </h3>
        <StatisticsRangeTabs
          range={range}
          onChange={setRange}
          labelKeys={RANGE_LABELS}
        />
      </div>
      <p className="statistics-quiet">{t("statistics.activityChart.hint")}</p>

      {!hasRecorded ? (
        <p className="statistics-quiet">
          {t("statistics.activityChart.empty")}
        </p>
      ) : (
        <StatisticsAreaSeries
          points={chartPoints}
          range={range}
          dense={range !== "7"}
          ariaLabel={t("statistics.activityChart.title")}
          spanLabel={spanLabel}
          tooltipFor={(point) => {
            const raw = points.find((row) => row.day === point.day);
            return t("statistics.activityChart.dayTooltip", {
              day: point.day,
              added: String(raw?.chars_added ?? point.value),
              net: String(raw?.net_chars ?? 0),
            });
          }}
        />
      )}
    </section>
  );
}
