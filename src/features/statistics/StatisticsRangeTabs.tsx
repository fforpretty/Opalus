import { useT, type MessageKey } from "../../i18n";
import type { ChartSeriesKey } from "./chartMath";

type StatisticsRangeTabsProps = {
  range: ChartSeriesKey;
  onChange: (range: ChartSeriesKey) => void;
  labelKeys: Record<ChartSeriesKey, MessageKey>;
  ariaLabel?: string;
};

export function StatisticsRangeTabs({
  range,
  onChange,
  labelKeys,
  ariaLabel,
}: StatisticsRangeTabsProps) {
  const t = useT();
  return (
    <div className="statistics-range-tabs" role="tablist" aria-label={ariaLabel}>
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
          onClick={() => onChange(key)}
        >
          {t(labelKeys[key])}
        </button>
      ))}
    </div>
  );
}
