import { PageHeader } from "../../components/PageHeader";
import { knowledgeTypeDisplayName, useT } from "../../i18n";
import type { ProjectStatistics } from "../../services/statistics";

type StatisticsKnowledgeSectionProps = {
  stats: ProjectStatistics;
};

export function StatisticsKnowledgeSection({
  stats,
}: StatisticsKnowledgeSectionProps) {
  const t = useT();
  const knowledge = stats.knowledge;
  const maxTypeCount = Math.max(
    1,
    ...knowledge.by_type.map((row) => row.entry_count),
  );

  return (
    <section className="panel statistics-section">
      <PageHeader title={t("statistics.knowledge.title")} />
      <dl className="statistics-metrics">
        <div className="statistics-metrics__item">
          <dt>{t("statistics.knowledge.entries")}</dt>
          <dd>{knowledge.entry_count}</dd>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.knowledge.tags")}</dt>
          <dd>{knowledge.tag_count}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.knowledge.taggedEntries", {
              count: String(knowledge.tagged_entry_count),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.knowledge.relationships")}</dt>
          <dd>{knowledge.relationship_count}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.knowledge.pendingSuggestions", {
              count: String(knowledge.pending_suggestion_count),
            })}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.knowledge.chapterEntryLinks")}</dt>
          <dd>{knowledge.chapter_entry_relationship_count}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.knowledge.chapterEntryLinksHint")}
          </p>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.knowledge.entryChars")}</dt>
          <dd>{knowledge.entry_content_char_count}</dd>
          <p className="statistics-metrics__hint">
            {t("statistics.knowledge.entryCharsHint")}
          </p>
        </div>
      </dl>

      <h3 className="statistics-subsection-title">
        {t("statistics.knowledge.byType")}
      </h3>
      {knowledge.by_type.length === 0 ? (
        <p className="statistics-quiet">{t("statistics.knowledge.noTypes")}</p>
      ) : (
        <ul className="statistics-bars">
          {knowledge.by_type.map((row) => {
            const width = Math.round((row.entry_count / maxTypeCount) * 100);
            const label = knowledgeTypeDisplayName({
              id: row.type_id,
              name: row.type_name,
              is_builtin: row.is_builtin,
            });
            return (
              <li key={row.type_id} className="statistics-bars__item">
                <div className="statistics-bars__label-row">
                  <span className="statistics-bars__label">{label}</span>
                  <span className="statistics-bars__value">
                    {row.entry_count}
                  </span>
                </div>
                <div className="statistics-bars__track" aria-hidden="true">
                  <div
                    className="statistics-bars__fill"
                    style={{ width: `${width}%` }}
                  />
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
