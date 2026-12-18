import { PageHeader } from "../../components/PageHeader";
import { useT } from "../../i18n";
import {
  recentlyEditedTitle,
  type RecentlyEditedItem,
} from "../../services/recentEdits";

type StatisticsActivitySectionProps = {
  items: RecentlyEditedItem[];
};

export function StatisticsActivitySection({
  items,
}: StatisticsActivitySectionProps) {
  const t = useT();

  return (
    <section className="panel statistics-section">
      <PageHeader
        title={t("statistics.activity.title")}
        description={t("statistics.activity.description")}
      />
      {items.length === 0 ? (
        <p className="statistics-quiet">{t("statistics.activity.empty")}</p>
      ) : (
        <ul className="statistics-list">
          {items.map((item) => {
            const title = recentlyEditedTitle(item);
            const kindLabel =
              item.kind === "chapter"
                ? t("home.recentlyEdited.kindChapter")
                : t("home.recentlyEdited.kindKnowledge");
            return (
              <li
                key={`${item.kind}:${item.id}`}
                className="statistics-list__item"
              >
                <span className="statistics-list__title">{title}</span>
                <span className="statistics-list__meta">
                  {kindLabel} · {item.project_name}
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
