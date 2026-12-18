import { useCallback, useEffect, useState } from "react";
import { EmptyState } from "../components/EmptyState";
import { PageHeader } from "../components/PageHeader";
import { subscribeAgentDataChanged } from "../features/agent/agentDataChanged";
import { StatisticsActivitySection } from "../features/statistics/StatisticsActivitySection";
import { StatisticsKnowledgeSection } from "../features/statistics/StatisticsKnowledgeSection";
import { StatisticsOverviewSection } from "../features/statistics/StatisticsOverviewSection";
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

const ALL_PROJECTS = "__all__";
const ACTIVITY_LIMIT = 20;

type StatisticsPageProps = {
  /** Last Writing workspace project — preferred default selection. */
  preferredProjectId?: string | null;
};

export function StatisticsPage({
  preferredProjectId = null,
}: StatisticsPageProps) {
  const t = useT();
  const [projects, setProjects] = useState<Project[]>([]);
  const [selectedKey, setSelectedKey] = useState<string>(ALL_PROJECTS);
  const [workspace, setWorkspace] = useState<WorkspaceStatistics | null>(null);
  const [projectStats, setProjectStats] = useState<ProjectStatistics | null>(
    null,
  );
  const [recentItems, setRecentItems] = useState<RecentlyEditedItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadFailed, setLoadFailed] = useState(false);
  const [initialized, setInitialized] = useState(false);

  const refresh = useCallback(async () => {
    setLoading(true);
    setLoadFailed(false);
    try {
      const rows = await listProjects(true);
      setProjects(rows);

      let effectiveKey = selectedKey;
      if (!initialized) {
        if (
          preferredProjectId &&
          rows.some((project) => project.id === preferredProjectId)
        ) {
          effectiveKey = preferredProjectId;
        } else if (rows.length > 0) {
          const sorted = [...rows].sort((a, b) =>
            b.updated_at.localeCompare(a.updated_at),
          );
          effectiveKey = sorted[0]?.id ?? ALL_PROJECTS;
        } else {
          effectiveKey = ALL_PROJECTS;
        }
        setSelectedKey(effectiveKey);
        setInitialized(true);
      } else if (
        selectedKey !== ALL_PROJECTS &&
        !rows.some((project) => project.id === selectedKey)
      ) {
        effectiveKey = ALL_PROJECTS;
        setSelectedKey(ALL_PROJECTS);
      }

      const projectId =
        effectiveKey === ALL_PROJECTS ? null : effectiveKey;

      const [workspaceResult, projectResult, recentResult] =
        await Promise.all([
          getWorkspaceStatistics(),
          projectId
            ? getProjectStatistics(projectId)
            : Promise.resolve(null),
          listRecentlyEdited(ACTIVITY_LIMIT),
        ]);

      setWorkspace(workspaceResult);
      setProjectStats(projectResult);
      setRecentItems(
        projectId
          ? recentResult.filter((item) => item.project_id === projectId)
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
  }, [initialized, preferredProjectId, selectedKey]);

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

  const selectedProjectId =
    selectedKey === ALL_PROJECTS ? null : selectedKey;

  return (
    <div className="page-stack statistics-page">
      <PageHeader
        title={t("statistics.title")}
        description={t("statistics.lede")}
      />

      <div className="statistics-toolbar">
        <label className="statistics-toolbar__field">
          <span className="statistics-toolbar__label">
            {t("statistics.projectFilter")}
          </span>
          <select
            value={selectedKey}
            disabled={loading && !initialized}
            onChange={(event) => setSelectedKey(event.target.value)}
          >
            <option value={ALL_PROJECTS}>
              {t("statistics.projectFilter.all")}
            </option>
            {projects.map((project) => (
              <option key={project.id} value={project.id}>
                {project.name}
              </option>
            ))}
          </select>
        </label>
        <button
          type="button"
          className="button--quiet button--sm"
          disabled={loading}
          onClick={() => void refresh()}
        >
          {t("statistics.refresh")}
        </button>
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
        <>
          {selectedProjectId === null ? (
            <StatisticsOverviewSection
              workspace={workspace}
              onSelectProject={(projectId) => setSelectedKey(projectId)}
            />
          ) : null}

          {selectedProjectId !== null && projectStats ? (
            <>
              <StatisticsWritingSection stats={projectStats} />
              <StatisticsKnowledgeSection stats={projectStats} />
            </>
          ) : null}

          <StatisticsActivitySection items={recentItems} />
        </>
      ) : null}
    </div>
  );
}
