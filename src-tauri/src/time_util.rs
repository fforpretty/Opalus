use std::time::{SystemTime, UNIX_EPOCH};

/// Returns a UTC timestamp as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn utc_now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    format_unix_secs(secs)
}

/// Local calendar day `YYYY-MM-DD` for writing activity buckets.
///
/// Uses the OS local clock (Windows `GetLocalTime`). Non-Windows builds fall
/// back to the UTC calendar day from [`utc_now_iso`].
pub fn local_calendar_day() -> String {
    #[cfg(windows)]
    {
        windows_local_calendar_day()
    }
    #[cfg(not(windows))]
    {
        utc_now_iso().chars().take(10).collect()
    }
}

#[cfg(windows)]
fn windows_local_calendar_day() -> String {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTime);
    }

    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!("{:04}-{:02}-{:02}", st.year, st.month, st.day)
}

/// Shift a `YYYY-MM-DD` civil day by `delta_days` (can be negative).
pub fn shift_calendar_day(day: &str, delta_days: i64) -> Option<String> {
    let (y, m, d) = parse_ymd(day)?;
    let abs = days_from_civil(y, m, d)? + delta_days;
    let (ny, nm, nd) = civil_from_days(abs)?;
    Some(format!("{ny:04}-{nm:02}-{nd:02}"))
}

/// Inclusive list of calendar days from `start` through `end` (YYYY-MM-DD).
pub fn calendar_day_range_inclusive(start: &str, end: &str) -> Option<Vec<String>> {
    let (sy, sm, sd) = parse_ymd(start)?;
    let (ey, em, ed) = parse_ymd(end)?;
    let mut cursor = days_from_civil(sy, sm, sd)?;
    let end_days = days_from_civil(ey, em, ed)?;
    if cursor > end_days {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    while cursor <= end_days {
        let (y, m, d) = civil_from_days(cursor)?;
        out.push(format!("{y:04}-{m:02}-{d:02}"));
        cursor += 1;
    }
    Some(out)
}

/// Monday (ISO) of the week containing `day`, as YYYY-MM-DD.
pub fn start_of_iso_week(day: &str) -> Option<String> {
    let (y, m, d) = parse_ymd(day)?;
    let abs = days_from_civil(y, m, d)?;
    // civil_from_days epoch weekday: 1970-01-01 was Thursday.
    // days_from_civil uses days since 1970-01-01 when using unix-aligned civil?
    // Our days_from_civil uses Howard Hinnant algorithm with epoch 1970-01-01 = 0.
    let weekday = ((abs % 7) + 7) % 7; // 0=Thu for unix epoch... need Mon=0
    // 1970-01-01 Thursday → Mon offset: Thu=3 if Mon=0 (Mon=0..Sun=6)
    // weekday_from_unix: (abs + 3) % 7 == 0 for Thursday? 
    // Standard: days since 1970-01-01, weekday = (4 + abs) % 7 with Sun=0
    // ISO Mon=0: (abs + 3) % 7 where abs=0 → 3 = Thursday. Yes Mon=0.
    let iso_weekday = ((abs + 3).rem_euclid(7)) as i64; // 0=Mon .. 6=Sun
    shift_calendar_day(day, -iso_weekday)
}

/// First day of the month containing `day`.
pub fn start_of_month(day: &str) -> Option<String> {
    let (y, m, _) = parse_ymd(day)?;
    Some(format!("{y:04}-{m:02}-01"))
}

fn parse_ymd(day: &str) -> Option<(i32, u32, u32)> {
    if day.len() != 10 || day.as_bytes().get(4) != Some(&b'-') || day.as_bytes().get(7) != Some(&b'-')
    {
        return None;
    }
    let y: i32 = day[0..4].parse().ok()?;
    let m: u32 = day[5..7].parse().ok()?;
    let d: u32 = day[8..10].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

/// Days since civil 1970-01-01 (Hinnant).
fn days_from_civil(y: i32, m: u32, d: u32) -> Option<i64> {
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut y = y;
    let m = m as i32;
    let d = d as i32;
    if m <= 2 {
        y -= 1;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy as u64;
    Some(era as i64 * 146_097 + doe as i64 - 719_468)
}

fn civil_from_days(days: i64) -> Option<(i32, u32, u32)> {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    Some((y as i32, m as u32, d as u32))
}

fn format_unix_secs(secs: u64) -> String {
    const SECS_PER_DAY: u64 = 86_400;
    const DAYS_FROM_CIVIL_EPOCH_TO_UNIX: i64 = 719_468;

    let days = (secs / SECS_PER_DAY) as i64 + DAYS_FROM_CIVIL_EPOCH_TO_UNIX;
    let time_of_day = secs % SECS_PER_DAY;
    let hour = time_of_day / 3_600;
    let minute = (time_of_day % 3_600) / 60;
    let second = time_of_day % 60;

    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = (days - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = (year_of_era as i64) + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::{
        format_unix_secs, shift_calendar_day, start_of_iso_week, start_of_month,
    };

    #[test]
    fn formats_known_unix_epoch_day() {
        assert_eq!(format_unix_secs(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_secs(1_704_067_200), "2024-01-01T00:00:00Z");
    }

    #[test]
    fn calendar_helpers_align_week_and_month() {
        // 2026-03-18 is Wednesday.
        assert_eq!(
            start_of_iso_week("2026-03-18").as_deref(),
            Some("2026-03-16")
        );
        assert_eq!(start_of_month("2026-03-18").as_deref(), Some("2026-03-01"));
        assert_eq!(
            shift_calendar_day("2026-03-01", -1).as_deref(),
            Some("2026-02-28")
        );
    }
}
