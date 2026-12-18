use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;

#[derive(Debug, Clone, Default)]
pub struct ActivityTotals {
    pub chars_added: i64,
    pub chars_removed: i64,
    pub net_chars: i64,
    pub active_days: i64,
}

#[derive(Debug, Clone)]
pub struct DayActivityRow {
    pub day: String,
    pub chars_added: i64,
    pub chars_removed: i64,
    pub net_chars: i64,
    pub save_events: i64,
}

/// Upsert length-delta into `(day, project_id)`. No-op when all deltas are zero
/// and we still want to count a save? Caller should skip when content unchanged.
pub fn upsert_day_delta(
    connection: &Connection,
    day: &str,
    project_id: &str,
    chars_added: i64,
    chars_removed: i64,
    net_chars: i64,
) -> Result<(), AppError> {
    connection.execute(
        "INSERT INTO writing_day_stats (
            day, project_id, chars_added, chars_removed, net_chars, save_events
         ) VALUES (?1, ?2, ?3, ?4, ?5, 1)
         ON CONFLICT(day, project_id) DO UPDATE SET
            chars_added = chars_added + excluded.chars_added,
            chars_removed = chars_removed + excluded.chars_removed,
            net_chars = net_chars + excluded.net_chars,
            save_events = save_events + 1",
        params![day, project_id, chars_added, chars_removed, net_chars],
    )?;
    Ok(())
}

pub fn sum_range(
    connection: &Connection,
    project_id: Option<&str>,
    start_day: &str,
    end_day: &str,
) -> Result<ActivityTotals, AppError> {
    let (added, removed, net, active_days) = if let Some(project_id) = project_id {
        connection.query_row(
            "SELECT
                COALESCE(SUM(chars_added), 0),
                COALESCE(SUM(chars_removed), 0),
                COALESCE(SUM(net_chars), 0),
                COUNT(*)
             FROM writing_day_stats
             WHERE project_id = ?1
               AND day >= ?2 AND day <= ?3
               AND (chars_added > 0 OR chars_removed > 0 OR net_chars != 0)",
            params![project_id, start_day, end_day],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )?
    } else {
        connection.query_row(
            "SELECT
                COALESCE(SUM(chars_added), 0),
                COALESCE(SUM(chars_removed), 0),
                COALESCE(SUM(net_chars), 0),
                COUNT(DISTINCT day)
             FROM writing_day_stats
             WHERE day >= ?1 AND day <= ?2
               AND (chars_added > 0 OR chars_removed > 0 OR net_chars != 0)",
            params![start_day, end_day],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )?
    };

    Ok(ActivityTotals {
        chars_added: added,
        chars_removed: removed,
        net_chars: net,
        active_days,
    })
}

/// Distinct active days for a project (or whole workspace) since tracking began.
pub fn count_active_days(
    connection: &Connection,
    project_id: Option<&str>,
) -> Result<i64, AppError> {
    if let Some(project_id) = project_id {
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM writing_day_stats
             WHERE project_id = ?1
               AND (chars_added > 0 OR chars_removed > 0 OR net_chars != 0)",
            params![project_id],
            |row| row.get(0),
        )?;
        Ok(count)
    } else {
        let count: i64 = connection.query_row(
            "SELECT COUNT(DISTINCT day) FROM writing_day_stats
             WHERE chars_added > 0 OR chars_removed > 0 OR net_chars != 0",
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
) -> Result<Vec<DayActivityRow>, AppError> {
    let mut out = Vec::new();
    if let Some(project_id) = project_id {
        let mut stmt = connection.prepare(
            "SELECT day, chars_added, chars_removed, net_chars, save_events
             FROM writing_day_stats
             WHERE project_id = ?1 AND day >= ?2 AND day <= ?3
             ORDER BY day ASC",
        )?;
        let rows = stmt.query_map(params![project_id, start_day, end_day], |row| {
            Ok(DayActivityRow {
                day: row.get(0)?,
                chars_added: row.get(1)?,
                chars_removed: row.get(2)?,
                net_chars: row.get(3)?,
                save_events: row.get(4)?,
            })
        })?;
        for row in rows {
            out.push(row?);
        }
    } else {
        let mut stmt = connection.prepare(
            "SELECT day,
                    SUM(chars_added),
                    SUM(chars_removed),
                    SUM(net_chars),
                    SUM(save_events)
             FROM writing_day_stats
             WHERE day >= ?1 AND day <= ?2
             GROUP BY day
             ORDER BY day ASC",
        )?;
        let rows = stmt.query_map(params![start_day, end_day], |row| {
            Ok(DayActivityRow {
                day: row.get(0)?,
                chars_added: row.get(1)?,
                chars_removed: row.get(2)?,
                net_chars: row.get(3)?,
                save_events: row.get(4)?,
            })
        })?;
        for row in rows {
            out.push(row?);
        }
    }
    Ok(out)
}

pub fn get_day(
    connection: &Connection,
    day: &str,
    project_id: &str,
) -> Result<Option<DayActivityRow>, AppError> {
    let row = connection
        .query_row(
            "SELECT day, chars_added, chars_removed, net_chars, save_events
             FROM writing_day_stats
             WHERE day = ?1 AND project_id = ?2",
            params![day, project_id],
            |row| {
                Ok(DayActivityRow {
                    day: row.get(0)?,
                    chars_added: row.get(1)?,
                    chars_removed: row.get(2)?,
                    net_chars: row.get(3)?,
                    save_events: row.get(4)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}
