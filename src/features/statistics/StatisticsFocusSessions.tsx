import { useMemo } from "react";
import { PageHeader } from "../../components/PageHeader";
import { useT } from "../../i18n";
import type { FocusRecentSession } from "../../services/statistics";
import { formatFocusDuration } from "./StatisticsFocusOverview";

type StatisticsFocusSessionsProps = {
  sessions: FocusRecentSession[];
};

function formatClock(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return iso;
  }
  return date.toLocaleString(undefined, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function StatisticsFocusSessions({
  sessions,
}: StatisticsFocusSessionsProps) {
  const t = useT();
  const maxSeconds = useMemo(
    () => Math.max(1, ...sessions.map((session) => session.active_seconds)),
    [sessions],
  );

  return (
    <section className="panel statistics-section">
      <PageHeader
        title={t("statistics.focusSessions.title")}
        description={t("statistics.focusSessions.description")}
      />
      {sessions.length === 0 ? (
        <p className="statistics-quiet">{t("statistics.focusSessions.empty")}</p>
      ) : (
        <ul className="statistics-focus-sessions">
          {sessions.map((session) => {
            const width = Math.round(
              (session.active_seconds / maxSeconds) * 100,
            );
            return (
              <li key={session.id} className="statistics-focus-sessions__item">
                <div className="statistics-focus-sessions__main">
                  <div className="statistics-focus-sessions__headline">
                    <span className="statistics-focus-sessions__duration">
                      {formatFocusDuration(session.active_seconds)}
                    </span>
                    <span className="statistics-focus-sessions__status">
                      {session.activity_kind === "knowledge"
                        ? t("statistics.focusSessions.kindKnowledge")
                        : session.activity_kind === "agent"
                          ? t("statistics.focusSessions.kindAgent")
                          : t("statistics.focusSessions.kindChapter")}
                      {" · "}
                      {session.status === "completed"
                        ? t("statistics.focusSessions.statusCompleted")
                        : t("statistics.focusSessions.statusInterrupted")}
                    </span>
                  </div>
                  <span className="statistics-focus-sessions__meta">
                    {formatClock(session.started_at)} →{" "}
                    {formatClock(session.ended_at)}
                  </span>
                  <div
                    className="statistics-focus-sessions__track"
                    aria-hidden="true"
                  >
                    <div
                      className="statistics-focus-sessions__fill"
                      style={{ width: `${width}%` }}
                    />
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
