import { useMemo } from "react";
import { PageHeader } from "../../components/PageHeader";
import { useT } from "../../i18n";
import type { WritingActivityStats } from "../../services/statistics";
import { StatisticsSparkline } from "./StatisticsAreaSeries";

type StatisticsWritingOverviewProps = {
  totalWordCount: number;
  activity: WritingActivityStats;
  variant?: "workspace" | "project";
};

export function StatisticsWritingOverview({
  totalWordCount,
  activity,
  variant = "workspace",
}: StatisticsWritingOverviewProps) {
  const t = useT();
  const sparkValues = useMemo(
    () => activity.series_7.map((point) => point.chars_added),
    [activity.series_7],
  );

  return (
    <section className="panel statistics-section">
      <PageHeader
        title={t("statistics.writingOverview.title")}
        description={
          variant === "project"
            ? t("statistics.writingOverview.descriptionProject")
            : t("statistics.writingOverview.description")
        }
      />
      <dl className="statistics-metrics">
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writingOverview.stock")}</dt>
          <dd>{totalWordCount}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.writingOverview.stockHint")}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writingOverview.todayAdded")}</dt>
          <dd>{activity.today.chars_added}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.writingOverview.netLine", {
              net: String(activity.today.net_chars),
              removed: String(activity.today.chars_removed),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writingOverview.weekAdded")}</dt>
          <dd>{activity.week.chars_added}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.writingOverview.netLine", {
              net: String(activity.week.net_chars),
              removed: String(activity.week.chars_removed),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writingOverview.monthAdded")}</dt>
          <dd>{activity.month.chars_added}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.writingOverview.netLine", {
              net: String(activity.month.net_chars),
              removed: String(activity.month.chars_removed),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writingOverview.activeDays")}</dt>
          <dd>{activity.active_days}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.writingOverview.activeDaysHint")}
          </p>
        </div>
      </dl>
      <div className="statistics-sparkline-row">
        <span className="statistics-sparkline-row__label">
          {t("statistics.sparkline.activity7")}
        </span>
        <StatisticsSparkline
          values={sparkValues}
          ariaLabel={t("statistics.sparkline.activity7")}
        />
      </div>
    </section>
  );
}
