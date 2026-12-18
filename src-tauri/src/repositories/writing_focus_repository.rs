use rusqlite::{params, Connection};

use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct FocusSegmentInsert {
    pub id: String,
    pub activity_kind: String,
    pub project_id: Option<String>,
    pub entity_id: String,
    pub started_at: String,
    pub ended_at: String,
    pub active_seconds: i64,
    pub added_chars: i64,
    pub removed_chars: i64,
    pub local_day: String,
    pub status: String,
}

#[derive(Debug, Clone, Default)]
pub struct FocusRangeTotals {
    pub active_seconds: i64,
    pub session_count: i64,
    pub max_session_seconds: i64,
}

#[derive(Debug, Clone)]
pub struct FocusDayRow {
    pub day: String,
    pub active_seconds: i64,
    pub session_count: i64,
}

#[derive(Debug, Clone)]
pub struct FocusSessionRow {
    pub id: String,
    pub activity_kind: String,
    pub project_id: Option<String>,
    pub entity_id: String,
    pub started_at: String,
    pub ended_at: String,
    pub active_seconds: i64,
    pub added_chars: i64,
    pub removed_chars: i64,
    pub local_day: String,
    pub status: String,
}

fn valid_kind(kind: &str) -> bool {
    matches!(kind, "chapter" | "knowledge" | "agent")
}

pub fn insert_segments(
    connection: &Connection,
    segments: &[FocusSegmentInsert],
) -> Result<(), AppError> {
    let mut stmt = connection.prepare(
        "INSERT INTO writing_focus_sessions (
            id, activity_kind, project_id, entity_id, started_at, ended_at,
            active_seconds, added_chars, removed_chars, local_day, status
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    for segment in segments {
        if segment.active_seconds < 0
            || segment.added_chars < 0
            || segment.removed_chars < 0
            || segment.local_day.len() != 10
            || segment.entity_id.is_empty()
            || !valid_kind(&segment.activity_kind)
            || (segment.status != "completed" && segment.status != "interrupted")
        {
            return Err(AppError::Validation(
                "invalid writing focus segment".to_string(),
            ));
        }
        stmt.execute(params![
            segment.id,
            segment.activity_kind,
            segment.project_id,
            segment.entity_id,
            segment.started_at,
            segment.ended_at,
            segment.active_seconds,
            segment.added_chars,
            segment.removed_chars,
            segment.local_day,
            segment.status,
        ])?;
    }
    Ok(())
}

pub fn sum_range(
    connection: &Connection,
    project_id: Option<&str>,
    start_day: &str,
    end_day: &str,
) -> Result<FocusRangeTotals, AppError> {
    if let Some(project_id) = project_id {
        connection.query_row(
            "SELECT
                COALESCE(SUM(active_seconds), 0),
                COUNT(*),
                COALESCE(MAX(active_seconds), 0)
             FROM writing_focus_sessions
             WHERE project_id = ?1 AND local_day >= ?2 AND local_day <= ?3",
            params![project_id, start_day, end_day],
            |row| {
                Ok(FocusRangeTotals {
                    active_seconds: row.get(0)?,
                    session_count: row.get(1)?,
                    max_session_seconds: row.get(2)?,
                })
            },
        )
    } else {
        connection.query_row(
            "SELECT
                COALESCE(SUM(active_seconds), 0),
                COUNT(*),
                COALESCE(MAX(active_seconds), 0)
             FROM writing_focus_sessions
             WHERE local_day >= ?1 AND local_day <= ?2",
            params![start_day, end_day],
            |row| {
                Ok(FocusRangeTotals {
                    active_seconds: row.get(0)?,
                    session_count: row.get(1)?,
                    max_session_seconds: row.get(2)?,
                })
            },
        )
    }
    .map_err(AppError::from)
}

pub fn count_active_days(
    connection: &Connection,
    project_id: Option<&str>,
) -> Result<i64, AppError> {
    if let Some(project_id) = project_id {
        let count: i64 = connection.query_row(
            "SELECT COUNT(DISTINCT local_day) FROM writing_focus_sessions
             WHERE project_id = ?1 AND active_seconds > 0",
            params![project_id],
            |row| row.get(0),
        )?;
        Ok(count)
    } else {
        let count: i64 = connection.query_row(
            "SELECT COUNT(DISTINCT local_day) FROM writing_focus_sessions
             WHERE active_seconds > 0",
            [],
            |row| row.get(0),
        )?;
        Ok(count)
    }
}

pub fn list_days_in_range(
    connection: &Connection,
    project_id: Option<&str>,
    start_day: &str,
    end_day: &str,
) -> Result<Vec<FocusDayRow>, AppError> {
    let mut out = Vec::new();
    if let Some(project_id) = project_id {
        let mut stmt = connection.prepare(
            "SELECT local_day,
                    COALESCE(SUM(active_seconds), 0),
                    COUNT(*)
             FROM writing_focus_sessions
             WHERE project_id = ?1 AND local_day >= ?2 AND local_day <= ?3
             GROUP BY local_day
             ORDER BY local_day ASC",
        )?;
        let rows = stmt.query_map(params![project_id, start_day, end_day], |row| {
            Ok(FocusDayRow {
                day: row.get(0)?,
                active_seconds: row.get(1)?,
                session_count: row.get(2)?,
            })
        })?;
        for row in rows {
            out.push(row?);
        }
    } else {
        let mut stmt = connection.prepare(
            "SELECT local_day,
                    COALESCE(SUM(active_seconds), 0),
                    COUNT(*)
             FROM writing_focus_sessions
             WHERE local_day >= ?1 AND local_day <= ?2
             GROUP BY local_day
             ORDER BY local_day ASC",
        )?;
        let rows = stmt.query_map(params![start_day, end_day], |row| {
            Ok(FocusDayRow {
                day: row.get(0)?,
                active_seconds: row.get(1)?,
                session_count: row.get(2)?,
            })
        })?;
        for row in rows {
            out.push(row?);
        }
    }
    Ok(out)
}

pub fn list_recent_sessions(
    connection: &Connection,
    project_id: Option<&str>,
    limit: usize,
) -> Result<Vec<FocusSessionRow>, AppError> {
    let limit_i = limit as i64;
    let mut out = Vec::new();
    if let Some(project_id) = project_id {
        let mut stmt = connection.prepare(
            "SELECT id, activity_kind, project_id, entity_id, started_at, ended_at,
                    active_seconds, added_chars, removed_chars, local_day, status
             FROM writing_focus_sessions
             WHERE project_id = ?1
             ORDER BY ended_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![project_id, limit_i], |row| {
            Ok(FocusSessionRow {
                id: row.get(0)?,
                activity_kind: row.get(1)?,
                project_id: row.get(2)?,
                entity_id: row.get(3)?,
                started_at: row.get(4)?,
                ended_at: row.get(5)?,
                active_seconds: row.get(6)?,
                added_chars: row.get(7)?,
                removed_chars: row.get(8)?,
                local_day: row.get(9)?,
                status: row.get(10)?,
            })
        })?;
        for row in rows {
            out.push(row?);
        }
    } else {
        let mut stmt = connection.prepare(
            "SELECT id, activity_kind, project_id, entity_id, started_at, ended_at,
                    active_seconds, added_chars, removed_chars, local_day, status
             FROM writing_focus_sessions
             ORDER BY ended_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit_i], |row| {
            Ok(FocusSessionRow {
                id: row.get(0)?,
                activity_kind: row.get(1)?,
                project_id: row.get(2)?,
                entity_id: row.get(3)?,
                started_at: row.get(4)?,
                ended_at: row.get(5)?,
                active_seconds: row.get(6)?,
                added_chars: row.get(7)?,
                removed_chars: row.get(8)?,
                local_day: row.get(9)?,
                status: row.get(10)?,
            })
        })?;
        for row in rows {
            out.push(row?);
        }
    }
    Ok(out)
}
