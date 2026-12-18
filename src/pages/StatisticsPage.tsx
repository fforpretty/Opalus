import { useCallback, useEffect, useMemo, useState } from "react";
import { EmptyState } from "../components/EmptyState";
import { subscribeAgentDataChanged } from "../features/agent/agentDataChanged";
import { StatisticsActivityChart } from "../features/statistics/StatisticsActivityChart";
import { StatisticsActivitySection } from "../features/statistics/StatisticsActivitySection";
import { StatisticsFocusChart } from "../features/statistics/StatisticsFocusChart";
import { StatisticsFocusOverview } from "../features/statistics/StatisticsFocusOverview";
import { StatisticsFocusSessions } from "../features/statistics/StatisticsFocusSessions";
import { StatisticsKnowledgeSection } from "../features/statistics/StatisticsKnowledgeSection";
import { StatisticsOverviewSection } from "../features/statistics/StatisticsOverviewSection";
import { StatisticsWritingOverview } from "../features/statistics/StatisticsWritingOverview";
import { StatisticsWritingSection } from "../features/statistics/StatisticsWritingSection";
import { useT } from "../i18n";
import { listProjects } from "../services/projects";
import {
  listRecentlyEdited,
  type RecentlyEditedItem,
} from "../services/recentEdits";
import {
  getProjectStatistics,
  getWorkspaceStatistics,
  type ProjectStatistics,
  type WorkspaceStatistics,
} from "../services/statistics";
import type { Project } from "../types/project";

const ACTIVITY_LIMIT = 5;

type StatsScope = "workspace" | "project";

type StatisticsPageProps = {
  /** Last Writing workspace project — preferred when opening Project scope. */
  preferredProjectId?: string | null;
};

export function StatisticsPage({
  preferredProjectId = null,
}: StatisticsPageProps) {
  const t = useT();
  const [projects, setProjects] = useState<Project[]>([]);
  const [scope, setScope] = useState<StatsScope>("workspace");
  const [projectId, setProjectId] = useState<string | null>(null);
  const [workspace, setWorkspace] = useState<WorkspaceStatistics | null>(null);
  const [projectStats, setProjectStats] = useState<ProjectStatistics | null>(
    null,
  );
  const [recentItems, setRecentItems] = useState<RecentlyEditedItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadFailed, setLoadFailed] = useState(false);
  const [initialized, setInitialized] = useState(false);

  const pickDefaultProjectId = useCallback(
    (rows: Project[]) => {
      if (
        preferredProjectId &&
        rows.some((project) => project.id === preferredProjectId)
      ) {
        return preferredProjectId;
      }
      if (rows.length === 0) {
        return null;
      }
      const sorted = [...rows].sort((a, b) =>
        b.updated_at.localeCompare(a.updated_at),
      );
      return sorted[0]?.id ?? null;
    },
    [preferredProjectId],
  );

  const refresh = useCallback(async () => {
    setLoading(true);
    setLoadFailed(false);
    try {
      const rows = await listProjects(true);
      setProjects(rows);

      let nextProjectId = projectId;
      if (!initialized) {
        nextProjectId = pickDefaultProjectId(rows);
        setProjectId(nextProjectId);
        setInitialized(true);
      } else if (
        nextProjectId !== null &&
        !rows.some((project) => project.id === nextProjectId)
      ) {
        nextProjectId = pickDefaultProjectId(rows);
        setProjectId(nextProjectId);
        if (nextProjectId === null) {
          setScope("workspace");
        }
      }

      const activeProjectId =
        scope === "project" ? nextProjectId : null;

      const [workspaceResult, projectResult, recentResult] =
        await Promise.all([
          getWorkspaceStatistics(),
          activeProjectId
            ? getProjectStatistics(activeProjectId)
            : Promise.resolve(null),
          listRecentlyEdited(ACTIVITY_LIMIT),
        ]);

      setWorkspace(workspaceResult);
      setProjectStats(projectResult);
      setRecentItems(
        activeProjectId
          ? recentResult.filter((item) => item.project_id === activeProjectId)
          : recentResult,
      );
    } catch {
      setLoadFailed(true);
      setWorkspace(null);
      setProjectStats(null);
      setRecentItems([]);
    } finally {
      setLoading(false);
    }
  }, [initialized, pickDefaultProjectId, projectId, scope]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(
    () =>
      subscribeAgentDataChanged(() => {
        void refresh();
      }),
    [refresh],
  );

  const selectedProject = useMemo(
    () => projects.find((project) => project.id === projectId) ?? null,
    [projects, projectId],
  );

  function openProjectScope(nextId: string) {
    setProjectId(nextId);
    setScope("project");
  }

  return (
    <div className="page-stack statistics-page">
      <div className="statistics-chrome">
        <div
          className="statistics-scope-tabs"
          role="tablist"
          aria-label={t("statistics.scope.aria")}
        >
          <button
            type="button"
            role="tab"
            aria-selected={scope === "workspace"}
            className={
              scope === "workspace"
                ? "statistics-scope-tabs__btn is-active"
                : "statistics-scope-tabs__btn"
            }
            onClick={() => setScope("workspace")}
          >
            {t("statistics.scope.workspace")}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={scope === "project"}
            className={
              scope === "project"
                ? "statistics-scope-tabs__btn is-active"
                : "statistics-scope-tabs__btn"
            }
            onClick={() => setScope("project")}
          >
            {t("statistics.scope.project")}
          </button>
        </div>

        <div className="statistics-chrome__actions">
          {scope === "project" ? (
            <label className="statistics-toolbar__field">
              <span className="statistics-toolbar__label">
                {t("statistics.projectFilter")}
              </span>
              <select
                value={projectId ?? ""}
                disabled={loading && !initialized}
                onChange={(event) => {
                  const value = event.target.value;
                  if (value) {
                    setProjectId(value);
                  }
                }}
              >
                {projects.length === 0 ? (
                  <option value="">{t("statistics.projectFilter.none")}</option>
                ) : null}
                {projects.map((project) => (
                  <option key={project.id} value={project.id}>
                    {project.name}
                  </option>
                ))}
              </select>
            </label>
          ) : null}
          <button
            type="button"
            className="button--quiet button--sm"
            disabled={loading}
            onClick={() => void refresh()}
          >
            {t("statistics.refresh")}
          </button>
        </div>
      </div>

      {loading ? <p className="status">{t("statistics.loading")}</p> : null}
      {loadFailed ? (
        <p className="status status--error">{t("errors.generic")}</p>
      ) : null}

      {!loading && !loadFailed && projects.length === 0 ? (
        <EmptyState
          title={t("statistics.empty.title")}
          description={t("statistics.empty.description")}
        />
      ) : null}

      {!loading && !loadFailed && projects.length > 0 && workspace ? (
        scope === "workspace" ? (
          <div className="statistics-region">
            <div className="statistics-region__banner">
              <p className="statistics-region__kicker">
                {t("statistics.scope.workspace")}
              </p>
              <h3 className="statistics-region__title">
                {t("statistics.workspace.bannerTitle")}
              </h3>
              <p className="statistics-region__lede">
                {t("statistics.workspace.bannerLede")}
              </p>
            </div>

            <StatisticsWritingOverview
              totalWordCount={workspace.total_word_count}
              activity={workspace.activity}
              variant="workspace"
            />
            <StatisticsFocusOverview focus={workspace.focus} />
            <div className="statistics-chart-pair">
              <StatisticsActivityChart activity={workspace.activity} />
              <StatisticsFocusChart focus={workspace.focus} />
            </div>
            <StatisticsFocusSessions sessions={workspace.focus.recent_sessions} />
            <StatisticsOverviewSection
              workspace={workspace}
              onSelectProject={openProjectScope}
            />
            <StatisticsActivitySection items={recentItems} />
          </div>
        ) : (
          <div className="statistics-region">
            <div className="statistics-region__banner">
              <p className="statistics-region__kicker">
                {t("statistics.scope.project")}
              </p>
              <h3 className="statistics-region__title">
                {selectedProject?.name ??
                  projectStats?.project_name ??
                  t("statistics.project.untitled")}
              </h3>
              <p className="statistics-region__lede">
                {t("statistics.project.bannerLede")}
              </p>
            </div>

            {projectId && projectStats ? (
              <>
                <StatisticsWritingOverview
                  totalWordCount={projectStats.writing.total_word_count}
                  activity={projectStats.activity}
                  variant="project"
                />
                <StatisticsFocusOverview focus={projectStats.focus} />
                <div className="statistics-chart-pair">
                  <StatisticsActivityChart activity={projectStats.activity} />
                  <StatisticsFocusChart focus={projectStats.focus} />
                </div>
                <StatisticsFocusSessions
                  sessions={projectStats.focus.recent_sessions}
                />
                <StatisticsWritingSection stats={projectStats} />
                <StatisticsKnowledgeSection stats={projectStats} />
                <StatisticsActivitySection items={recentItems} />
              </>
            ) : (
              <EmptyState
                title={t("statistics.project.emptyTitle")}
                description={t("statistics.project.emptyDescription")}
              />
            )}
          </div>
        )
      ) : null}
    </div>
  );
}
