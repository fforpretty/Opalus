import { useMemo, useState } from "react";
import { useT, type MessageKey } from "../../i18n";
import type { FocusDayPoint, WritingFocusStats } from "../../services/statistics";
import type { ChartSeriesKey } from "./chartMath";
import { formatFocusDuration } from "./StatisticsFocusOverview";
import { StatisticsHeatStrip } from "./StatisticsHeatStrip";
import { StatisticsRangeTabs } from "./StatisticsRangeTabs";

type StatisticsFocusChartProps = {
  focus: WritingFocusStats;
};

const RANGE_LABELS: Record<ChartSeriesKey, MessageKey> = {
  "7": "statistics.focusChart.range7",
  "30": "statistics.focusChart.range30",
  "90": "statistics.focusChart.range90",
};

function seriesFor(focus: WritingFocusStats, key: ChartSeriesKey): FocusDayPoint[] {
  switch (key) {
    case "7":
      return focus.series_7;
    case "30":
      return focus.series_30;
    case "90":
      return focus.series_90;
  }
}

export function StatisticsFocusChart({ focus }: StatisticsFocusChartProps) {
  const t = useT();
  const [range, setRange] = useState<ChartSeriesKey>("7");
  const points = seriesFor(focus, range);
  const chartPoints = useMemo(
    () =>
      points.map((point) => ({
        day: point.day,
        value: point.active_seconds,
        recorded: point.recorded,
      })),
    [points],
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
        <StatisticsRangeTabs
          range={range}
          onChange={setRange}
          labelKeys={RANGE_LABELS}
        />
      </div>
      <p className="statistics-quiet">{t("statistics.focusChart.hint")}</p>

      {!hasRecorded ? (
        <p className="statistics-quiet">{t("statistics.focusChart.empty")}</p>
      ) : (
        <StatisticsHeatStrip
          points={chartPoints}
          range={range}
          ariaLabel={t("statistics.focusChart.title")}
          spanLabel={spanLabel}
          tooltipFor={(point) => {
            const raw = points.find((row) => row.day === point.day);
            return t("statistics.focusChart.dayTooltip", {
              day: point.day,
              duration: formatFocusDuration(raw?.active_seconds ?? point.value),
              sessions: String(raw?.session_count ?? 0),
            });
          }}
        />
      )}
    </section>
  );
}
