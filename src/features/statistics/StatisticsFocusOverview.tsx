import { useMemo } from "react";
import { PageHeader } from "../../components/PageHeader";
import { useT } from "../../i18n";
import type { WritingFocusStats } from "../../services/statistics";
import { StatisticsSparkline } from "./StatisticsAreaSeries";

type StatisticsFocusOverviewProps = {
  focus: WritingFocusStats;
};

function formatDuration(totalSeconds: number): string {
  const seconds = Math.max(0, Math.floor(totalSeconds));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rem = seconds % 60;
  if (hours > 0) {
    return `${hours}h ${minutes}m`;
  }
  if (minutes > 0) {
    return `${minutes}m ${rem}s`;
  }
  return `${rem}s`;
}

export function StatisticsFocusOverview({
  focus,
}: StatisticsFocusOverviewProps) {
  const t = useT();
  const sparkValues = useMemo(
    () => focus.series_7.map((point) => point.active_seconds),
    [focus.series_7],
  );

  return (
    <section className="panel statistics-section">
      <PageHeader
        title={t("statistics.focusOverview.title")}
        description={t("statistics.focusOverview.description")}
      />
      <dl className="statistics-metrics">
        <div className="statistics-metrics__item">
          <dt>{t("statistics.focusOverview.today")}</dt>
          <dd>{formatDuration(focus.today.active_seconds)}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.focusOverview.sessionsLine", {
              count: String(focus.today.session_count),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.focusOverview.week")}</dt>
          <dd>{formatDuration(focus.week.active_seconds)}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.focusOverview.sessionsLine", {
              count: String(focus.week.session_count),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.focusOverview.month")}</dt>
          <dd>{formatDuration(focus.month.active_seconds)}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.focusOverview.sessionsLine", {
              count: String(focus.month.session_count),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.focusOverview.avgSession")}</dt>
          <dd>{formatDuration(focus.week.avg_session_seconds)}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.focusOverview.avgSessionHint")}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.focusOverview.longestSession")}</dt>
          <dd>{formatDuration(focus.week.max_session_seconds)}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.focusOverview.longestSessionHint")}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.focusOverview.activeDays")}</dt>
          <dd>{focus.active_days}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.focusOverview.activeDaysHint")}
          </p>
        </div>
      </dl>
      <div className="statistics-sparkline-row">
        <span className="statistics-sparkline-row__label">
          {t("statistics.sparkline.focus7")}
        </span>
        <StatisticsSparkline
          values={sparkValues}
          ariaLabel={t("statistics.sparkline.focus7")}
        />
      </div>
    </section>
  );
}

export { formatDuration as formatFocusDuration };
