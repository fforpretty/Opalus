use std::collections::HashMap;

use rusqlite::Connection;

use crate::error::AppError;
use crate::models::{
    ActivityPeriodTotals, KnowledgeStatistics, ProjectStatistics, WorkspaceStatistics,
    WritingActivityStats, WritingDayPoint, WritingStatistics,
};
use crate::repositories::{statistics_repository, writing_activity_repository};
use crate::services::project_guard;
use crate::time_util::{
    calendar_day_range_inclusive, local_calendar_day, shift_calendar_day, start_of_iso_week,
    start_of_month,
};

const RECENT_CHAPTER_LIMIT: usize = 10;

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
}
