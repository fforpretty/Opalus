import { PageHeader } from "../../components/PageHeader";
import { useT } from "../../i18n";
import type { ProjectStatistics } from "../../services/statistics";
import { StatisticsDonut } from "./StatisticsDonut";

type StatisticsWritingSectionProps = {
  stats: ProjectStatistics;
};

export function StatisticsWritingSection({
  stats,
}: StatisticsWritingSectionProps) {
  const t = useT();
  const writing = stats.writing;
  const maxVolumeWords = Math.max(
    1,
    ...writing.volumes.map((volume) => volume.word_count),
  );
  const statusSlices = [
    {
      id: "draft",
      label: t("chapter.status.draft"),
      value: writing.chapters_by_status.draft,
      tone: "a" as const,
    },
    {
      id: "in_progress",
      label: t("chapter.status.in_progress"),
      value: writing.chapters_by_status.in_progress,
      tone: "b" as const,
    },
    {
      id: "completed",
      label: t("chapter.status.completed"),
      value: writing.chapters_by_status.completed,
      tone: "c" as const,
    },
  ];

  return (
    <section className="panel statistics-section">
      <PageHeader
        title={t("statistics.writing.title")}
        description={t("statistics.writing.description")}
      />
      <dl className="statistics-metrics">
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writing.words")}</dt>
          <dd>{writing.total_word_count}</dd>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writing.volumes")}</dt>
          <dd>{writing.volume_count}</dd>
        </div>
        <div className="statistics-metrics__item">
          <dt>{t("statistics.writing.chapters")}</dt>
          <dd>{writing.chapter_count}</dd>
        </div>
      </dl>

      <h3 className="statistics-subsection-title">
        {t("statistics.writing.byStatus")}
      </h3>
      <StatisticsDonut
        slices={statusSlices}
        ariaLabel={t("statistics.writing.byStatus")}
        emptyLabel={t("statistics.donut.empty")}
      />

      {(writing.longest_chapter || writing.shortest_chapter) && (
        <>
          <h3 className="statistics-subsection-title">
            {t("statistics.writing.extremes")}
          </h3>
          <dl className="statistics-metrics">
            {writing.longest_chapter ? (
              <div className="statistics-metrics__item">
                <dt>{t("statistics.writing.longest")}</dt>
                <dd className="statistics-metrics__text">
                  {writing.longest_chapter.title}
                </dd>
                <p className="statistics-metrics__hint">
                  {t("statistics.writing.extremeMeta", {
                    words: String(writing.longest_chapter.word_count),
                  })}
                </p>
              </div>
            ) : null}
            {writing.shortest_chapter ? (
              <div className="statistics-metrics__item">
                <dt>{t("statistics.writing.shortest")}</dt>
                <dd className="statistics-metrics__text">
                  {writing.shortest_chapter.title}
                </dd>
                <p className="statistics-metrics__hint">
                  {t("statistics.writing.extremeMeta", {
                    words: String(writing.shortest_chapter.word_count),
                  })}
                </p>
              </div>
            ) : null}
          </dl>
        </>
      )}

      <h3 className="statistics-subsection-title">
        {t("statistics.writing.distribution")}
      </h3>
      {writing.chapter_word_buckets.length === 0 ? (
        <p className="statistics-quiet">{t("statistics.writing.noRecent")}</p>
      ) : (
        <ul className="statistics-bars">
          {writing.chapter_word_buckets.map((bucket) => {
            const maxBucket = Math.max(
              1,
              ...writing.chapter_word_buckets.map((item) => item.count),
            );
            const width = Math.round((bucket.count / maxBucket) * 100);
            return (
              <li key={bucket.label} className="statistics-bars__item">
                <div className="statistics-bars__label-row">
                  <span className="statistics-bars__label">{bucket.label}</span>
                  <span className="statistics-bars__value">{bucket.count}</span>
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

      <h3 className="statistics-subsection-title">
        {t("statistics.writing.byVolume")}
      </h3>
      {writing.volumes.length === 0 ? (
        <p className="statistics-quiet">{t("statistics.writing.noVolumes")}</p>
      ) : (
        <ul className="statistics-bars">
          {writing.volumes.map((volume) => {
            const width = Math.round(
              (volume.word_count / maxVolumeWords) * 100,
            );
            return (
              <li key={volume.volume_id} className="statistics-bars__item">
                <div className="statistics-bars__label-row">
                  <span className="statistics-bars__label">
                    {volume.volume_title}
                  </span>
                  <span className="statistics-bars__value">
                    {t("statistics.writing.volumeMeta", {
                      words: String(volume.word_count),
                      chapters: String(volume.chapter_count),
                    })}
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

      <h3 className="statistics-subsection-title">
        {t("statistics.writing.recent")}
      </h3>
      {writing.recent_chapters.length === 0 ? (
        <p className="statistics-quiet">{t("statistics.writing.noRecent")}</p>
      ) : (
        <ul className="statistics-list">
          {writing.recent_chapters.map((chapter) => (
            <li key={chapter.id} className="statistics-list__item">
              <span className="statistics-list__title">{chapter.title}</span>
              <span className="statistics-list__meta">
                {t("statistics.writing.recentMeta", {
                  words: String(chapter.word_count),
                  status:
                    chapter.status === "draft"
                      ? t("chapter.status.draft")
                      : chapter.status === "in_progress"
                        ? t("chapter.status.in_progress")
                        : t("chapter.status.completed"),
                })}
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
