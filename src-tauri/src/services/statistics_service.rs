use std::collections::HashMap;

use rusqlite::Connection;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{
    ActivityPeriodTotals, FocusDayPoint, FocusPeriodTotals, FocusRecentSession, KnowledgeStatistics,
    PersistWritingFocusSegmentInput, ProjectStatistics, WorkspaceStatistics, WritingActivityStats,
    WritingDayPoint, WritingFocusStats, WritingStatistics,
};
use crate::repositories::{
    statistics_repository, writing_activity_repository, writing_focus_repository,
};
use crate::services::project_guard;
use crate::time_util::{
    calendar_day_range_inclusive, local_calendar_day, shift_calendar_day, start_of_iso_week,
    start_of_month,
};

const RECENT_CHAPTER_LIMIT: usize = 10;
const RECENT_FOCUS_SESSION_LIMIT: usize = 5;

fn period_totals(
    connection: &Connection,
    project_id: Option<&str>,
    start: &str,
    end: &str,
) -> Result<ActivityPeriodTotals, AppError> {
    let totals =
        writing_activity_repository::sum_range(connection, project_id, start, end)?;
    Ok(ActivityPeriodTotals {
        chars_added: totals.chars_added,
        chars_removed: totals.chars_removed,
        net_chars: totals.net_chars,
    })
}

fn build_series(
    connection: &Connection,
    project_id: Option<&str>,
    as_of_day: &str,
    days: i64,
) -> Result<Vec<WritingDayPoint>, AppError> {
    let start = shift_calendar_day(as_of_day, -(days - 1)).ok_or_else(|| {
        AppError::Validation(format!("invalid as_of_day for series: {as_of_day}"))
    })?;
    let range = calendar_day_range_inclusive(&start, as_of_day).ok_or_else(|| {
        AppError::Validation(format!("invalid day range {start}..{as_of_day}"))
    })?;
    let rows =
        writing_activity_repository::list_days_in_range(connection, project_id, &start, as_of_day)?;
    let mut by_day: HashMap<String, writing_activity_repository::DayActivityRow> = HashMap::new();
    for row in rows {
        by_day.insert(row.day.clone(), row);
    }
    Ok(range
        .into_iter()
        .map(|day| {
            if let Some(row) = by_day.get(&day) {
                WritingDayPoint {
                    day,
                    chars_added: row.chars_added,
                    chars_removed: row.chars_removed,
                    net_chars: row.net_chars,
                    recorded: true,
                }
            } else {
                WritingDayPoint {
                    day,
                    chars_added: 0,
                    chars_removed: 0,
                    net_chars: 0,
                    recorded: false,
                }
            }
        })
        .collect())
}

fn build_activity(
    connection: &Connection,
    project_id: Option<&str>,
    as_of_day: &str,
) -> Result<WritingActivityStats, AppError> {
    let week_start = start_of_iso_week(as_of_day).ok_or_else(|| {
        AppError::Validation(format!("invalid as_of_day for week: {as_of_day}"))
    })?;
    let month_start = start_of_month(as_of_day).ok_or_else(|| {
        AppError::Validation(format!("invalid as_of_day for month: {as_of_day}"))
    })?;

    Ok(WritingActivityStats {
        as_of_day: as_of_day.to_string(),
        today: period_totals(connection, project_id, as_of_day, as_of_day)?,
        week: period_totals(connection, project_id, &week_start, as_of_day)?,
        month: period_totals(connection, project_id, &month_start, as_of_day)?,
        active_days: writing_activity_repository::count_active_days(connection, project_id)?,
        series_7: build_series(connection, project_id, as_of_day, 7)?,
        series_30: build_series(connection, project_id, as_of_day, 30)?,
        series_90: build_series(connection, project_id, as_of_day, 90)?,
    })
}

fn focus_period_totals(
    connection: &Connection,
    project_id: Option<&str>,
    start: &str,
    end: &str,
) -> Result<FocusPeriodTotals, AppError> {
    let totals = writing_focus_repository::sum_range(connection, project_id, start, end)?;
    let avg = if totals.session_count > 0 {
        totals.active_seconds / totals.session_count
    } else {
        0
    };
    Ok(FocusPeriodTotals {
        active_seconds: totals.active_seconds,
        session_count: totals.session_count,
        avg_session_seconds: avg,
        max_session_seconds: totals.max_session_seconds,
    })
}

fn build_focus_series(
    connection: &Connection,
    project_id: Option<&str>,
    as_of_day: &str,
    days: i64,
) -> Result<Vec<FocusDayPoint>, AppError> {
    let start = shift_calendar_day(as_of_day, -(days - 1)).ok_or_else(|| {
        AppError::Validation(format!("invalid as_of_day for focus series: {as_of_day}"))
    })?;
    let range = calendar_day_range_inclusive(&start, as_of_day).ok_or_else(|| {
        AppError::Validation(format!("invalid day range {start}..{as_of_day}"))
    })?;
    let rows =
        writing_focus_repository::list_days_in_range(connection, project_id, &start, as_of_day)?;
    let mut by_day: HashMap<String, writing_focus_repository::FocusDayRow> = HashMap::new();
    for row in rows {
        by_day.insert(row.day.clone(), row);
    }
    Ok(range
        .into_iter()
        .map(|day| {
            if let Some(row) = by_day.get(&day) {
                FocusDayPoint {
                    day,
                    active_seconds: row.active_seconds,
                    session_count: row.session_count,
                    recorded: true,
                }
            } else {
                FocusDayPoint {
                    day,
                    active_seconds: 0,
                    session_count: 0,
                    recorded: false,
                }
            }
        })
        .collect())
}

fn build_focus(
    connection: &Connection,
    project_id: Option<&str>,
    as_of_day: &str,
) -> Result<WritingFocusStats, AppError> {
    let week_start = start_of_iso_week(as_of_day).ok_or_else(|| {
        AppError::Validation(format!("invalid as_of_day for focus week: {as_of_day}"))
    })?;
    let month_start = start_of_month(as_of_day).ok_or_else(|| {
        AppError::Validation(format!("invalid as_of_day for focus month: {as_of_day}"))
    })?;
    let recent = writing_focus_repository::list_recent_sessions(
        connection,
        project_id,
        RECENT_FOCUS_SESSION_LIMIT,
    )?;

    Ok(WritingFocusStats {
        as_of_day: as_of_day.to_string(),
        today: focus_period_totals(connection, project_id, as_of_day, as_of_day)?,
        week: focus_period_totals(connection, project_id, &week_start, as_of_day)?,
        month: focus_period_totals(connection, project_id, &month_start, as_of_day)?,
        active_days: writing_focus_repository::count_active_days(connection, project_id)?,
        series_7: build_focus_series(connection, project_id, as_of_day, 7)?,
        series_30: build_focus_series(connection, project_id, as_of_day, 30)?,
        series_90: build_focus_series(connection, project_id, as_of_day, 90)?,
        recent_sessions: recent
            .into_iter()
            .map(|row| FocusRecentSession {
                id: row.id,
                activity_kind: row.activity_kind,
                project_id: row.project_id,
                entity_id: row.entity_id,
                started_at: row.started_at,
                ended_at: row.ended_at,
                active_seconds: row.active_seconds,
                status: row.status,
                local_day: row.local_day,
            })
            .collect(),
    })
}

pub fn persist_writing_focus_segments(
    connection: &Connection,
    segments: Vec<PersistWritingFocusSegmentInput>,
) -> Result<(), AppError> {
    if segments.is_empty() {
        return Ok(());
    }
    let inserts: Vec<writing_focus_repository::FocusSegmentInsert> = segments
        .into_iter()
        .map(|segment| writing_focus_repository::FocusSegmentInsert {
            id: Uuid::new_v4().to_string(),
            activity_kind: segment.activity_kind,
            project_id: segment.project_id,
            entity_id: segment.entity_id,
            started_at: segment.started_at,
            ended_at: segment.ended_at,
            active_seconds: segment.active_seconds,
            added_chars: segment.added_chars,
            removed_chars: segment.removed_chars,
            local_day: segment.local_day,
            status: segment.status,
        })
        .collect();
    let tx = connection.unchecked_transaction()?;
    writing_focus_repository::insert_segments(&tx, &inserts)?;
    tx.commit()?;
    Ok(())
}

pub fn get_workspace_statistics(
    connection: &Connection,
) -> Result<WorkspaceStatistics, AppError> {
    get_workspace_statistics_as_of(connection, &local_calendar_day())
}

pub fn get_workspace_statistics_as_of(
    connection: &Connection,
    as_of_day: &str,
) -> Result<WorkspaceStatistics, AppError> {
    Ok(WorkspaceStatistics {
        project_counts: statistics_repository::count_projects_by_status(connection)?,
        chapter_count: statistics_repository::count_all_chapters(connection)?,
        total_word_count: statistics_repository::sum_all_word_counts(connection)?,
        knowledge_entry_count: statistics_repository::count_all_knowledge_entries(connection)?,
        relationship_count: statistics_repository::count_all_relationships(connection)?,
        projects: statistics_repository::list_project_summaries(connection)?,
        activity: build_activity(connection, None, as_of_day)?,
        focus: build_focus(connection, None, as_of_day)?,
    })
}

pub fn get_project_statistics(
    connection: &Connection,
    project_id: &str,
) -> Result<ProjectStatistics, AppError> {
    get_project_statistics_as_of(connection, project_id, &local_calendar_day())
}

pub fn get_project_statistics_as_of(
    connection: &Connection,
    project_id: &str,
    as_of_day: &str,
) -> Result<ProjectStatistics, AppError> {
    project_guard::require_existing_project(connection, project_id)?;

    let (project_name, status, _) = statistics_repository::project_exists(connection, project_id)?
        .ok_or_else(|| AppError::NotFound(format!("project not found: {project_id}")))?;

    let writing = WritingStatistics {
        total_word_count: statistics_repository::sum_project_word_count(connection, project_id)?,
        volume_count: statistics_repository::count_project_volumes(connection, project_id)?,
        chapter_count: statistics_repository::count_project_chapters(connection, project_id)?,
        chapters_by_status: statistics_repository::count_chapters_by_status(
            connection, project_id,
        )?,
        volumes: statistics_repository::list_volume_word_counts(connection, project_id)?,
        recent_chapters: statistics_repository::list_recent_chapters(
            connection,
            project_id,
            RECENT_CHAPTER_LIMIT,
        )?,
        longest_chapter: statistics_repository::longest_chapter(connection, project_id)?,
        shortest_chapter: statistics_repository::shortest_chapter(connection, project_id)?,
        chapter_word_buckets: statistics_repository::chapter_word_buckets(connection, project_id)?,
    };

    let knowledge = KnowledgeStatistics {
        entry_count: statistics_repository::count_project_entries(connection, project_id)?,
        by_type: statistics_repository::list_entry_counts_by_type(connection, project_id)?,
        tag_count: statistics_repository::count_project_tags(connection, project_id)?,
        tagged_entry_count: statistics_repository::count_tagged_entries(connection, project_id)?,
        relationship_count: statistics_repository::count_project_relationships(
            connection, project_id,
        )?,
        chapter_entry_relationship_count: statistics_repository::count_chapter_entry_relationships(
            connection, project_id,
        )?,
        pending_suggestion_count: statistics_repository::count_pending_suggestions(
            connection, project_id,
        )?,
        entry_content_char_count: statistics_repository::sum_entry_content_chars(
            connection, project_id,
        )?,
    };

    Ok(ProjectStatistics {
        project_id: project_id.to_string(),
        project_name,
        status,
        writing,
        knowledge,
        activity: build_activity(connection, Some(project_id), as_of_day)?,
        focus: build_focus(connection, Some(project_id), as_of_day)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::models::{
        CreateChapterInput, CreateKnowledgeEntryInput, CreateProjectInput, CreateVolumeInput,
        ProjectStatus, SaveChapterContentInput, BUILTIN_CHARACTER_ID,
    };
    use crate::repositories::writing_activity_repository;
    use crate::services::{
        chapter_service, knowledge_entry_service, project_service, volume_service,
    };

    fn setup() -> Connection {
        db::open_memory_migrated().expect("migrated db")
    }

    fn seed_chapter(connection: &Connection) -> (String, String) {
        let project = project_service::create_project(
            connection,
            CreateProjectInput {
                name: "Stats".to_string(),
                description: None,
                status: Some(ProjectStatus::Active),
            },
        )
        .expect("project");
        let volume = volume_service::create_volume(
            connection,
            CreateVolumeInput {
                project_id: project.id.clone(),
                title: "Vol 1".to_string(),
                description: None,
            },
        )
        .expect("volume");
        let chapter = chapter_service::create_chapter(
            connection,
            CreateChapterInput {
                project_id: project.id.clone(),
                volume_id: volume.id,
                parent_id: None,
                title: "Ch 1".to_string(),
            },
        )
        .expect("chapter");
        (project.id, chapter.id)
    }

    #[test]
    fn workspace_and_project_stats_reflect_word_counts() {
        let connection = setup();
        let (project_id, chapter_id) = seed_chapter(&connection);
        let body = "你好世界";
        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id,
                content: body.to_string(),
            },
            "2026-03-18",
        )
        .expect("save");

        knowledge_entry_service::create_knowledge_entry(
            &connection,
            CreateKnowledgeEntryInput {
                project_id: project_id.clone(),
                type_id: BUILTIN_CHARACTER_ID.to_string(),
                name: "Alice".to_string(),
                summary: None,
                content: None,
                custom_fields: None,
            },
        )
        .expect("entry");

        let workspace =
            get_workspace_statistics_as_of(&connection, "2026-03-18").expect("workspace");
        assert_eq!(workspace.chapter_count, 1);
        assert_eq!(workspace.total_word_count, body.chars().count() as i64);
        assert_eq!(workspace.activity.today.chars_added, body.chars().count() as i64);
        assert_eq!(workspace.activity.today.net_chars, body.chars().count() as i64);
        assert_eq!(workspace.activity.active_days, 1);

        let project_stats =
            get_project_statistics_as_of(&connection, &project_id, "2026-03-18").expect("project");
        assert_eq!(
            project_stats.writing.total_word_count,
            body.chars().count() as i64
        );
        assert!(project_stats.writing.longest_chapter.is_some());
        assert_eq!(project_stats.activity.today.chars_added, body.chars().count() as i64);
    }

    #[test]
    fn length_delta_append_delete_and_identical_save() {
        let connection = setup();
        let (project_id, chapter_id) = seed_chapter(&connection);
        let day = "2026-03-18";

        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id.clone(),
                content: "abcd".to_string(),
            },
            day,
        )
        .expect("append");
        let after_add = writing_activity_repository::get_day(&connection, day, &project_id)
            .expect("get")
            .expect("row");
        assert_eq!(after_add.chars_added, 4);
        assert_eq!(after_add.chars_removed, 0);
        assert_eq!(after_add.net_chars, 4);
        assert_eq!(after_add.save_events, 1);

        // Identical content: no second event.
        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id.clone(),
                content: "abcd".to_string(),
            },
            day,
        )
        .expect("noop");
        let after_noop = writing_activity_repository::get_day(&connection, day, &project_id)
            .expect("get")
            .expect("row");
        assert_eq!(after_noop.save_events, 1);
        assert_eq!(after_noop.chars_added, 4);

        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id.clone(),
                content: "ab".to_string(),
            },
            day,
        )
        .expect("delete chars");
        let after_del = writing_activity_repository::get_day(&connection, day, &project_id)
            .expect("get")
            .expect("row");
        assert_eq!(after_del.chars_added, 4);
        assert_eq!(after_del.chars_removed, 2);
        assert_eq!(after_del.net_chars, 2);
        assert_eq!(after_del.save_events, 2);

        // Same-length replace → added 0, removed 0, net 0, but still a save event.
        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id,
                content: "xy".to_string(),
            },
            day,
        )
        .expect("replace");
        let after_replace = writing_activity_repository::get_day(&connection, day, &project_id)
            .expect("get")
            .expect("row");
        assert_eq!(after_replace.chars_added, 4);
        assert_eq!(after_replace.chars_removed, 2);
        assert_eq!(after_replace.net_chars, 2);
        assert_eq!(after_replace.save_events, 3);
    }

    #[test]
    fn failed_save_does_not_leave_activity() {
        let connection = setup();
        let (project_id, _) = seed_chapter(&connection);
        let err = chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: "missing-chapter".to_string(),
                content: "hello".to_string(),
            },
            "2026-03-18",
        )
        .expect_err("missing");
        assert!(matches!(err, AppError::NotFound(_)));
        let row = writing_activity_repository::get_day(&connection, "2026-03-18", &project_id)
            .expect("get");
        assert!(row.is_none());
    }

    #[test]
    fn delete_project_keeps_activity_history() {
        let connection = setup();
        let (project_id, chapter_id) = seed_chapter(&connection);
        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id,
                content: "keep-me".to_string(),
            },
            "2026-03-18",
        )
        .expect("save");
        project_service::delete_project(&connection, &project_id).expect("delete");
        let row = writing_activity_repository::get_day(&connection, "2026-03-18", &project_id)
            .expect("get")
            .expect("retained");
        assert_eq!(row.chars_added, 7);
        let workspace =
            get_workspace_statistics_as_of(&connection, "2026-03-18").expect("workspace");
        assert_eq!(workspace.activity.today.chars_added, 7);
        assert_eq!(workspace.chapter_count, 0);
        assert_eq!(workspace.total_word_count, 0);
    }

    #[test]
    fn cross_day_activity_buckets_separately() {
        let connection = setup();
        let (project_id, chapter_id) = seed_chapter(&connection);
        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id.clone(),
                content: "aaa".to_string(),
            },
            "2026-03-17",
        )
        .expect("day1");
        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id,
                content: "aaaaa".to_string(),
            },
            "2026-03-18",
        )
        .expect("day2");

        let d1 = writing_activity_repository::get_day(&connection, "2026-03-17", &project_id)
            .expect("get")
            .expect("d1");
        let d2 = writing_activity_repository::get_day(&connection, "2026-03-18", &project_id)
            .expect("get")
            .expect("d2");
        assert_eq!(d1.chars_added, 3);
        assert_eq!(d2.chars_added, 2);
        assert_eq!(d2.net_chars, 2);

        let stats =
            get_project_statistics_as_of(&connection, &project_id, "2026-03-18").expect("stats");
        assert_eq!(stats.activity.today.chars_added, 2);
        assert_eq!(stats.activity.active_days, 2);
        assert_eq!(stats.activity.series_7.len(), 7);
        let recorded: Vec<_> = stats
            .activity
            .series_7
            .iter()
            .filter(|p| p.recorded)
            .collect();
        assert_eq!(recorded.len(), 2);
    }

    #[test]
    fn focus_stats_aggregate_and_survive_project_delete() {
        use crate::models::PersistWritingFocusSegmentInput;

        let connection = setup();
        let (project_id, chapter_id) = seed_chapter(&connection);

        persist_writing_focus_segments(
            &connection,
            vec![
                PersistWritingFocusSegmentInput {
                    activity_kind: "chapter".to_string(),
                    project_id: Some(project_id.clone()),
                    entity_id: chapter_id.clone(),
                    started_at: "2026-03-18T10:00:00Z".to_string(),
                    ended_at: "2026-03-18T10:05:00Z".to_string(),
                    active_seconds: 120,
                    added_chars: 10,
                    removed_chars: 0,
                    local_day: "2026-03-18".to_string(),
                    status: "completed".to_string(),
                },
                PersistWritingFocusSegmentInput {
                    activity_kind: "knowledge".to_string(),
                    project_id: Some(project_id.clone()),
                    entity_id: chapter_id.clone(),
                    started_at: "2026-03-18T11:00:00Z".to_string(),
                    ended_at: "2026-03-18T11:01:00Z".to_string(),
                    active_seconds: 40,
                    added_chars: 2,
                    removed_chars: 1,
                    local_day: "2026-03-18".to_string(),
                    status: "interrupted".to_string(),
                },
                PersistWritingFocusSegmentInput {
                    activity_kind: "agent".to_string(),
                    project_id: None,
                    entity_id: "agent-session-1".to_string(),
                    started_at: "2026-03-18T12:00:00Z".to_string(),
                    ended_at: "2026-03-18T12:02:00Z".to_string(),
                    active_seconds: 60,
                    added_chars: 20,
                    removed_chars: 0,
                    local_day: "2026-03-18".to_string(),
                    status: "completed".to_string(),
                },
            ],
        )
        .expect("persist");

        let workspace =
            get_workspace_statistics_as_of(&connection, "2026-03-18").expect("workspace");
        assert_eq!(workspace.focus.today.active_seconds, 220);
        assert_eq!(workspace.focus.today.session_count, 3);
        assert_eq!(workspace.focus.today.max_session_seconds, 120);
        assert_eq!(workspace.focus.active_days, 1);
        assert!(workspace.focus.series_7.iter().any(|p| p.recorded && p.day == "2026-03-18"));
        assert_eq!(workspace.focus.recent_sessions.len(), 3);

        // Saving chapter content must not invent focus sessions.
        chapter_service::save_chapter_content_on_day(
            &connection,
            SaveChapterContentInput {
                id: chapter_id,
                content: "agent rewrite".to_string(),
            },
            "2026-03-18",
        )
        .expect("save");
        let after_save =
            get_workspace_statistics_as_of(&connection, "2026-03-18").expect("workspace");
        assert_eq!(after_save.focus.today.session_count, 3);

        project_service::delete_project(&connection, &project_id).expect("delete");
        let after_delete =
            get_workspace_statistics_as_of(&connection, "2026-03-18").expect("workspace");
        // Project-scoped rows retained; unbound agent row also remains.
        assert_eq!(after_delete.focus.today.active_seconds, 220);
        assert_eq!(after_delete.focus.today.session_count, 3);
    }

    #[test]
    fn focus_rejects_negative_active_seconds() {
        use crate::models::PersistWritingFocusSegmentInput;

        let connection = setup();
        let (project_id, chapter_id) = seed_chapter(&connection);
        let err = persist_writing_focus_segments(
            &connection,
            vec![PersistWritingFocusSegmentInput {
                activity_kind: "chapter".to_string(),
                project_id: Some(project_id),
                entity_id: chapter_id,
                started_at: "2026-03-18T10:00:00Z".to_string(),
                ended_at: "2026-03-18T10:05:00Z".to_string(),
                active_seconds: -1,
                added_chars: 0,
                removed_chars: 0,
                local_day: "2026-03-18".to_string(),
                status: "completed".to_string(),
            }],
        )
        .expect_err("negative");
        assert!(matches!(err, AppError::Validation(_)));
    }
}
