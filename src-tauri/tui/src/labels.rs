//! Short labels the graph's columns and the detail pane show.
//!
//! They read and word them as the GUI does (`src/lib/relative-time.ts`, `src/lib/initials.ts` and `src/lib/staging/commit-prefix.ts` in
//! the trunk repository at 259699f).

/// How long ago `timestamp` (seconds) was, as of `now_minute` (minutes since the epoch).
/// A zero timestamp is a row with no date, such as the WIP row, and has no label.
#[must_use]
pub fn relative(timestamp: i64, now_minute: i64) -> String {
    const HOUR: i64 = 60;
    const DAY: i64 = 1_440;
    const MONTH: i64 = 43_200;
    const YEAR: i64 = 525_600;

    if timestamp == 0 {
        return String::new();
    }

    let minutes_ago = now_minute - timestamp.div_euclid(60);
    if minutes_ago <= 0 {
        "just now".to_owned()
    } else if minutes_ago < HOUR {
        format!("{minutes_ago}m ago")
    } else if minutes_ago < DAY {
        format!("{}h ago", minutes_ago / HOUR)
    } else if minutes_ago < MONTH {
        format!("{}d ago", minutes_ago / DAY)
    } else if minutes_ago < YEAR {
        format!("{}mo ago", minutes_ago / MONTH)
    } else {
        format!("{}y ago", minutes_ago / YEAR)
    }
}

/// `timestamp` (seconds) as a date and time in English, "Dec 4, 2026, 12:14 AM".
///
/// That is how the GUI's `dateTimeLabel` words it. The GUI reads the clock in the viewer's zone; this reads
/// it at `offset_minutes` from UTC, the zone the author wrote it in. A zero timestamp has
/// no label.
#[must_use]
pub fn date_time(timestamp: i64, offset_minutes: i32) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    if timestamp == 0 {
        return String::new();
    }

    let minutes = timestamp.div_euclid(60) + i64::from(offset_minutes);
    let (year, month, day) = civil(minutes.div_euclid(1_440));
    let minute_of_day = minutes.rem_euclid(1_440);
    let (hour, minute) = (minute_of_day / 60, minute_of_day % 60);
    let meridiem = if hour < 12 { "AM" } else { "PM" };
    let clock_hour = match hour % 12 {
        0 => 12,
        other => other,
    };

    format!(
        "{} {day}, {year}, {clock_hour}:{minute:02} {meridiem}",
        MONTHS[month - 1]
    )
}

/// The year, month (1 to 12) and day of the month `days` after 1970-01-01, by Howard
/// Hinnant's `civil_from_days`.
fn civil(days: i64) -> (i64, usize, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    (year, usize::try_from(month).unwrap_or(1), day)
}

/// The first letters of the first and last words of `name`, upper-cased.
#[must_use]
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().and_then(|word| word.chars().next());
    let last = words.next_back().and_then(|word| word.chars().next());

    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

/// A conventional-commit summary split into its type, its whole header before the colon
/// (type, scope and `!`), and the text after it, as the GUI's `parseSummary` reads it.
#[must_use]
pub fn conventional(summary: &str) -> Option<(&str, &str, &str)> {
    let kind_end = summary
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(summary.len());
    if kind_end == 0 {
        return None;
    }

    let mut after = &summary[kind_end..];
    if let Some(scope) = after.strip_prefix('(') {
        let close = scope.find(')')?;
        if close == 0 {
            return None;
        }
        after = &scope[close + 1..];
    }
    after = after.strip_prefix('!').unwrap_or(after);
    let rest = after.strip_prefix(':')?;
    let header = &summary[..summary.len() - after.len()];

    Some((&summary[..kind_end], header, rest.trim_start()))
}

#[cfg(test)]
mod tests;
