use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;
use crate::models::{
    ChapterStatus, ChapterStatusCounts, ChapterWordBucket, ChapterWordExtreme, KnowledgeTypeCount,
    ProjectStatisticsSummary, ProjectStatus, ProjectStatusCounts, RecentChapterStat,
    VolumeWordCount,
};

pub fn count_projects_by_status(connection: &Connection) -> Result<ProjectStatusCounts, AppError> {
    let mut counts = ProjectStatusCounts {
        active: 0,
        on_hold: 0,
        completed: 0,
        archived: 0,
    };
    let mut stmt = connection.prepare(
        "SELECT status, COUNT(*) FROM projects GROUP BY status",
    )?;
    let rows = stmt.query_map([], |row| {
        let status: String = row.get(0)?;
        let count: i64 = row.get(1)?;
        Ok((status, count))
    })?;
    for row in rows {
        let (status, count) = row?;
        match status.as_str() {
            "active" => counts.active = count,
            "on_hold" => counts.on_hold = count,
            "completed" => counts.completed = count,
            "archived" => counts.archived = count,
            _ => {}
        }
    }
    Ok(counts)
}

pub fn count_all_chapters(connection: &Connection) -> Result<i64, AppError> {
    let count: i64 = connection.query_row("SELECT COUNT(*) FROM chapters", [], |row| row.get(0))?;
    Ok(count)
}

pub fn sum_all_word_counts(connection: &Connection) -> Result<i64, AppError> {
    let sum: i64 = connection.query_row(
        "SELECT COALESCE(SUM(word_count), 0) FROM chapters",
        [],
        |row| row.get(0),
    )?;
    Ok(sum)
}

pub fn count_all_knowledge_entries(connection: &Connection) -> Result<i64, AppError> {
    let count: i64 =
        connection.query_row("SELECT COUNT(*) FROM knowledge_entries", [], |row| {
            row.get(0)
        })?;
    Ok(count)
}

pub fn count_all_relationships(connection: &Connection) -> Result<i64, AppError> {
    let count: i64 =
        connection.query_row("SELECT COUNT(*) FROM relationships", [], |row| row.get(0))?;
    Ok(count)
}

pub fn list_project_summaries(
    connection: &Connection,
) -> Result<Vec<ProjectStatisticsSummary>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT
            p.id,
            p.name,
            p.status,
            p.updated_at,
            (SELECT COUNT(*) FROM chapters c WHERE c.project_id = p.id),
            (SELECT COALESCE(SUM(c.word_count), 0) FROM chapters c WHERE c.project_id = p.id),
            (SELECT COUNT(*) FROM knowledge_entries e WHERE e.project_id = p.id)
         FROM projects p
         ORDER BY p.updated_at DESC, p.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        let status_raw: String = row.get(2)?;
        Ok(ProjectStatisticsSummary {
            project_id: row.get(0)?,
            project_name: row.get(1)?,
            status: ProjectStatus::parse(&status_raw).unwrap_or(ProjectStatus::Active),
            updated_at: row.get(3)?,
            chapter_count: row.get(4)?,
            word_count: row.get(5)?,
            knowledge_entry_count: row.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn project_exists(
    connection: &Connection,
    project_id: &str,
) -> Result<Option<(String, ProjectStatus, String)>, AppError> {
    let row = connection
        .query_row(
            "SELECT name, status, updated_at FROM projects WHERE id = ?1",
            params![project_id],
            |row| {
                let name: String = row.get(0)?;
                let status_raw: String = row.get(1)?;
                let updated_at: String = row.get(2)?;
                Ok((name, status_raw, updated_at))
            },
        )
        .optional()?;
    Ok(row.map(|(name, status_raw, updated_at)| {
        (
            name,
            ProjectStatus::parse(&status_raw).unwrap_or(ProjectStatus::Active),
            updated_at,
        )
    }))
}

pub fn sum_project_word_count(connection: &Connection, project_id: &str) -> Result<i64, AppError> {
    let sum: i64 = connection.query_row(
        "SELECT COALESCE(SUM(word_count), 0) FROM chapters WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(sum)
}

pub fn count_project_chapters(connection: &Connection, project_id: &str) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM chapters WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn count_project_volumes(connection: &Connection, project_id: &str) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM volumes WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn count_chapters_by_status(
    connection: &Connection,
    project_id: &str,
) -> Result<ChapterStatusCounts, AppError> {
    let mut counts = ChapterStatusCounts {
        draft: 0,
        in_progress: 0,
        completed: 0,
    };
    let mut stmt = connection.prepare(
        "SELECT status, COUNT(*) FROM chapters WHERE project_id = ?1 GROUP BY status",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        let status: String = row.get(0)?;
        let count: i64 = row.get(1)?;
        Ok((status, count))
    })?;
    for row in rows {
        let (status, count) = row?;
        match status.as_str() {
            "draft" => counts.draft = count,
            "in_progress" => counts.in_progress = count,
            "completed" => counts.completed = count,
            _ => {}
        }
    }
    Ok(counts)
}

pub fn list_volume_word_counts(
    connection: &Connection,
    project_id: &str,
) -> Result<Vec<VolumeWordCount>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT
            v.id,
            v.title,
            (SELECT COUNT(*) FROM chapters c WHERE c.volume_id = v.id),
            (SELECT COALESCE(SUM(c.word_count), 0) FROM chapters c WHERE c.volume_id = v.id)
         FROM volumes v
         WHERE v.project_id = ?1
         ORDER BY v.sort_order ASC, v.title COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(VolumeWordCount {
            volume_id: row.get(0)?,
            volume_title: row.get(1)?,
            chapter_count: row.get(2)?,
            word_count: row.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn list_recent_chapters(
    connection: &Connection,
    project_id: &str,
    limit: usize,
) -> Result<Vec<RecentChapterStat>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT id, title, volume_id, word_count, status, updated_at
         FROM chapters
         WHERE project_id = ?1
         ORDER BY updated_at DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![project_id, limit as i64], |row| {
        let status_raw: String = row.get(4)?;
        Ok(RecentChapterStat {
            id: row.get(0)?,
            title: row.get(1)?,
            volume_id: row.get(2)?,
            word_count: row.get(3)?,
            status: ChapterStatus::parse(&status_raw).unwrap_or(ChapterStatus::Draft),
            updated_at: row.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn longest_chapter(
    connection: &Connection,
    project_id: &str,
) -> Result<Option<ChapterWordExtreme>, AppError> {
    let row = connection
        .query_row(
            "SELECT id, title, word_count FROM chapters
             WHERE project_id = ?1
             ORDER BY word_count DESC, title COLLATE NOCASE ASC
             LIMIT 1",
            params![project_id],
            |row| {
                Ok(ChapterWordExtreme {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    word_count: row.get(2)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

pub fn shortest_chapter(
    connection: &Connection,
    project_id: &str,
) -> Result<Option<ChapterWordExtreme>, AppError> {
    let row = connection
        .query_row(
            "SELECT id, title, word_count FROM chapters
             WHERE project_id = ?1
             ORDER BY word_count ASC, title COLLATE NOCASE ASC
             LIMIT 1",
            params![project_id],
            |row| {
                Ok(ChapterWordExtreme {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    word_count: row.get(2)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

/// Fixed buckets for chapter word-count distribution (Unicode chars).
pub fn chapter_word_buckets(
    connection: &Connection,
    project_id: &str,
) -> Result<Vec<ChapterWordBucket>, AppError> {
    let mut counts = [0i64; 5];
    let mut stmt = connection.prepare(
        "SELECT word_count FROM chapters WHERE project_id = ?1",
    )?;
    let rows = stmt.query_map(params![project_id], |row| row.get::<_, i64>(0))?;
    for row in rows {
        let n = row?;
        let idx = if n <= 0 {
            0
        } else if n <= 500 {
            1
        } else if n <= 2_000 {
            2
        } else if n <= 5_000 {
            3
        } else {
            4
        };
        counts[idx] += 1;
    }
    Ok(vec![
        ChapterWordBucket {
            label: "0".to_string(),
            count: counts[0],
        },
        ChapterWordBucket {
            label: "1–500".to_string(),
            count: counts[1],
        },
        ChapterWordBucket {
            label: "501–2000".to_string(),
            count: counts[2],
        },
        ChapterWordBucket {
            label: "2001–5000".to_string(),
            count: counts[3],
        },
        ChapterWordBucket {
            label: "5001+".to_string(),
            count: counts[4],
        },
    ])
}

pub fn count_chapter_entry_relationships(
    connection: &Connection,
    project_id: &str,
) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM relationships
         WHERE project_id = ?1
           AND (
             (source_type = 'chapter' AND target_type = 'knowledge_entry')
             OR (source_type = 'knowledge_entry' AND target_type = 'chapter')
           )",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn count_project_entries(connection: &Connection, project_id: &str) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM knowledge_entries WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn list_entry_counts_by_type(
    connection: &Connection,
    project_id: &str,
) -> Result<Vec<KnowledgeTypeCount>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT
            t.id,
            t.name,
            t.is_builtin,
            COALESCE(ec.cnt, 0) AS entry_count
         FROM knowledge_types t
         LEFT JOIN (
             SELECT type_id, COUNT(*) AS cnt
             FROM knowledge_entries
             WHERE project_id = ?1
             GROUP BY type_id
         ) ec ON ec.type_id = t.id
         WHERE t.is_builtin = 1
            OR t.project_id = ?1
         ORDER BY t.is_builtin DESC, t.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        let is_builtin: i64 = row.get(2)?;
        Ok(KnowledgeTypeCount {
            type_id: row.get(0)?,
            type_name: row.get(1)?,
            is_builtin: is_builtin != 0,
            entry_count: row.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn count_project_tags(connection: &Connection, project_id: &str) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM tags WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn count_tagged_entries(connection: &Connection, project_id: &str) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(DISTINCT et.entry_id)
         FROM knowledge_entry_tags et
         INNER JOIN knowledge_entries e ON e.id = et.entry_id
         WHERE e.project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn count_project_relationships(
    connection: &Connection,
    project_id: &str,
) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM relationships WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn count_pending_suggestions(
    connection: &Connection,
    project_id: &str,
) -> Result<i64, AppError> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM relationship_suggestions
         WHERE project_id = ?1 AND status = 'pending'",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn sum_entry_content_chars(
    connection: &Connection,
    project_id: &str,
) -> Result<i64, AppError> {
    // Approximate with SQLite length (Unicode characters for UTF-8 text).
    // Secondary metric only — not the primary writing word-count KPI.
    let sum: i64 = connection.query_row(
        "SELECT COALESCE(SUM(length(content)), 0)
         FROM knowledge_entries WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    Ok(sum)
}
