import { PageHeader } from "../../components/PageHeader";
import { useT } from "../../i18n";
import type { WorkspaceStatistics } from "../../services/statistics";
import { formatProjectStatus } from "../../types/project";
import { StatisticsDonut } from "./StatisticsDonut";

type StatisticsOverviewSectionProps = {
  workspace: WorkspaceStatistics;
  onSelectProject: (projectId: string) => void;
};

export function StatisticsOverviewSection({
  workspace,
  onSelectProject,
}: StatisticsOverviewSectionProps) {
  const t = useT();
  const { project_counts: counts } = workspace;
  const statusSlices = [
    {
      id: "active",
      label: t("project.status.active"),
      value: counts.active,
      tone: "a" as const,
    },
    {
      id: "on_hold",
      label: t("project.status.on_hold"),
      value: counts.on_hold,
      tone: "b" as const,
    },
    {
      id: "completed",
      label: t("project.status.completed"),
      value: counts.completed,
      tone: "c" as const,
    },
    {
      id: "archived",
      label: t("project.status.archived"),
      value: counts.archived,
      tone: "d" as const,
    },
  ];

  return (
    <>
      <section className="panel statistics-section">
        <PageHeader
          title={t("statistics.overview.title")}
          description={t("statistics.overview.description")}
        />
        <dl className="statistics-metrics">
          <div className="statistics-metrics__item">
            <dt>{t("statistics.overview.projects")}</dt>
            <dd>
              {counts.active +
                counts.on_hold +
                counts.completed +
                counts.archived}
            </dd>
          </div>
          <div className="statistics-metrics__item">
            <dt>{t("statistics.overview.chapters")}</dt>
            <dd>{workspace.chapter_count}</dd>
          </div>
          <div className="statistics-metrics__item">
            <dt>{t("statistics.overview.words")}</dt>
            <dd>{workspace.total_word_count}</dd>
          </div>
          <div className="statistics-metrics__item">
            <dt>{t("statistics.overview.entries")}</dt>
            <dd>{workspace.knowledge_entry_count}</dd>
          </div>
          <div className="statistics-metrics__item">
            <dt>{t("statistics.overview.relationships")}</dt>
            <dd>{workspace.relationship_count}</dd>
          </div>
        </dl>

        <h3 className="statistics-subsection-title">
          {t("statistics.overview.projectsByStatusTitle")}
        </h3>
        <StatisticsDonut
          slices={statusSlices}
          ariaLabel={t("statistics.overview.projectsByStatusTitle")}
          emptyLabel={t("statistics.donut.empty")}
        />
      </section>

      <section className="panel statistics-section">
        <PageHeader
          title={t("statistics.overview.projectsTable")}
          description={t("statistics.overview.projectsTableHint")}
        />
        {workspace.projects.length === 0 ? (
          <p className="statistics-quiet">{t("statistics.overview.noProjects")}</p>
        ) : (
          <div className="statistics-table-wrap">
            <table className="statistics-table">
              <thead>
                <tr>
                  <th scope="col">{t("statistics.col.project")}</th>
                  <th scope="col">{t("statistics.col.status")}</th>
                  <th scope="col">{t("statistics.col.chapters")}</th>
                  <th scope="col">{t("statistics.col.words")}</th>
                  <th scope="col">{t("statistics.col.entries")}</th>
                </tr>
              </thead>
              <tbody>
                {workspace.projects.map((row) => (
                  <tr key={row.project_id}>
                    <td>
                      <button
                        type="button"
                        className="statistics-table__link"
                        onClick={() => onSelectProject(row.project_id)}
                      >
                        {row.project_name}
                      </button>
                    </td>
                    <td>{formatProjectStatus(row.status)}</td>
                    <td>{row.chapter_count}</td>
                    <td>{row.word_count}</td>
                    <td>{row.knowledge_entry_count}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </>
  );
}
