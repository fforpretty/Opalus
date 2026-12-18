use rusqlite::Connection;

use crate::error::AppError;
use crate::models::{
    KnowledgeStatistics, ProjectStatistics, WorkspaceStatistics, WritingStatistics,
};
use crate::repositories::{chapter_repository, statistics_repository};
use crate::services::project_guard;

const RECENT_CHAPTER_LIMIT: usize = 10;

/// Ensure chapter `word_count` matches Unicode char length of stored content.
pub fn ensure_word_counts(connection: &Connection) -> Result<u64, AppError> {
    chapter_repository::backfill_word_counts(connection)
}

pub fn get_workspace_statistics(
    connection: &Connection,
) -> Result<WorkspaceStatistics, AppError> {
    ensure_word_counts(connection)?;
    Ok(WorkspaceStatistics {
        project_counts: statistics_repository::count_projects_by_status(connection)?,
        chapter_count: statistics_repository::count_all_chapters(connection)?,
        total_word_count: statistics_repository::sum_all_word_counts(connection)?,
        knowledge_entry_count: statistics_repository::count_all_knowledge_entries(connection)?,
        relationship_count: statistics_repository::count_all_relationships(connection)?,
        projects: statistics_repository::list_project_summaries(connection)?,
    })
}

pub fn get_project_statistics(
    connection: &Connection,
    project_id: &str,
) -> Result<ProjectStatistics, AppError> {
    project_guard::require_existing_project(connection, project_id)?;
    ensure_word_counts(connection)?;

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
    };

    let knowledge = KnowledgeStatistics {
        entry_count: statistics_repository::count_project_entries(connection, project_id)?,
        by_type: statistics_repository::list_entry_counts_by_type(connection, project_id)?,
        tag_count: statistics_repository::count_project_tags(connection, project_id)?,
        tagged_entry_count: statistics_repository::count_tagged_entries(connection, project_id)?,
        relationship_count: statistics_repository::count_project_relationships(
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
    use crate::services::{chapter_service, knowledge_entry_service, project_service, volume_service};

    fn setup() -> Connection {
        db::open_memory_migrated().expect("migrated db")
    }

    #[test]
    fn workspace_and_project_stats_reflect_word_counts() {
        let connection = setup();
        let project = project_service::create_project(
            &connection,
            CreateProjectInput {
                name: "Stats".to_string(),
                description: None,
                status: Some(ProjectStatus::Active),
            },
        )
        .expect("project");
        let volume = volume_service::create_volume(
            &connection,
            CreateVolumeInput {
                project_id: project.id.clone(),
                title: "Vol 1".to_string(),
                description: None,
            },
        )
        .expect("volume");
        let chapter = chapter_service::create_chapter(
            &connection,
            CreateChapterInput {
                project_id: project.id.clone(),
                volume_id: volume.id.clone(),
                parent_id: None,
                title: "Ch 1".to_string(),
            },
        )
        .expect("chapter");
        let body = "你好世界";
        chapter_service::save_chapter_content(
            &connection,
            SaveChapterContentInput {
                id: chapter.id.clone(),
                content: body.to_string(),
            },
        )
        .expect("save");

        knowledge_entry_service::create_knowledge_entry(
            &connection,
            CreateKnowledgeEntryInput {
                project_id: project.id.clone(),
                type_id: BUILTIN_CHARACTER_ID.to_string(),
                name: "Alice".to_string(),
                summary: None,
                content: None,
                custom_fields: None,
            },
        )
        .expect("entry");

        let workspace = get_workspace_statistics(&connection).expect("workspace");
        assert_eq!(workspace.chapter_count, 1);
        assert_eq!(workspace.total_word_count, body.chars().count() as i64);
        assert_eq!(workspace.knowledge_entry_count, 1);
        assert_eq!(workspace.projects.len(), 1);
        assert_eq!(workspace.projects[0].word_count, body.chars().count() as i64);

        let project_stats =
            get_project_statistics(&connection, &project.id).expect("project stats");
        assert_eq!(
            project_stats.writing.total_word_count,
            body.chars().count() as i64
        );
        assert_eq!(project_stats.writing.volume_count, 1);
        assert_eq!(project_stats.writing.chapter_count, 1);
        assert_eq!(project_stats.writing.volumes.len(), 1);
        assert_eq!(project_stats.knowledge.entry_count, 1);
        assert!(project_stats
            .knowledge
            .by_type
            .iter()
            .any(|row| row.type_id == BUILTIN_CHARACTER_ID && row.entry_count == 1));
    }

    #[test]
    fn backfill_updates_legacy_zero_word_counts() {
        let connection = setup();
        let project = project_service::create_project(
            &connection,
            CreateProjectInput {
                name: "Legacy".to_string(),
                description: None,
                status: Some(ProjectStatus::Active),
            },
        )
        .expect("project");
        let volume = volume_service::create_volume(
            &connection,
            CreateVolumeInput {
                project_id: project.id.clone(),
                title: "Vol".to_string(),
                description: None,
            },
        )
        .expect("volume");
        let chapter = chapter_service::create_chapter(
            &connection,
            CreateChapterInput {
                project_id: project.id.clone(),
                volume_id: volume.id,
                parent_id: None,
                title: "Body".to_string(),
            },
        )
        .expect("chapter");

        connection
            .execute(
                "UPDATE chapters SET content = ?1, word_count = 0 WHERE id = ?2",
                rusqlite::params!["abc", chapter.id],
            )
            .expect("legacy row");

        let updated = ensure_word_counts(&connection).expect("backfill");
        assert_eq!(updated, 1);
        let stats = get_project_statistics(&connection, &project.id).expect("stats");
        assert_eq!(stats.writing.total_word_count, 3);
    }
}
