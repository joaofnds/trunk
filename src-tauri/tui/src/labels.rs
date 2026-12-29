//! Worded as the GUI words them in `src/lib/relative-time.ts`, `src/lib/initials.ts` and
//! `src/lib/staging/commit-prefix.ts`, whose cases the tests here read too.

use trunk_git::calendar::CivilDate;

use crate::clock::{Minute, minutes_to};

const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;

/// A zero timestamp is a row with no date, such as the WIP row, and has no label.
#[must_use]
pub(crate) fn relative(timestamp: i64, now: Minute) -> String {
    const MONTH: i64 = 30 * DAY;
    const YEAR: i64 = 365 * DAY;

    if timestamp == 0 {
        return String::new();
    }

    let minutes_ago = now.since(timestamp);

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

/// Worded as the GUI's `dateTimeLabel` words it. The GUI reads the clock in the viewer's
/// zone, and this reads it at `offset_minutes` from UTC, the zone the author wrote it in.
#[must_use]
pub(crate) fn date_time(timestamp: i64, offset_minutes: i32) -> String {
    const NOON: i64 = 12;
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    if timestamp == 0 {
        return String::new();
    }

    let minutes = minutes_to(timestamp) + i64::from(offset_minutes);
    let CivilDate { year, month, day } = CivilDate::days_after_epoch(minutes.div_euclid(DAY));
    let minute_of_day = minutes.rem_euclid(DAY);
    let (hour, minute) = (minute_of_day / HOUR, minute_of_day % HOUR);
    let meridiem = if hour < NOON { "AM" } else { "PM" };
    let clock_hour = match hour % NOON {
        0 => NOON,
        other => other,
    };

    format!(
        "{} {day}, {year}, {clock_hour}:{minute:02} {meridiem}",
        MONTHS[usize::from(month) - 1]
    )
}

#[must_use]
pub(crate) fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().and_then(|word| word.chars().next());
    let last = words.next_back().and_then(|word| word.chars().next());

    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

/// As the GUI's `parseSummary` reads it: the type, the whole header before the colon, and
/// the text after it.
#[must_use]
pub(crate) fn conventional(summary: &str) -> Option<(&str, &str, &str)> {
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
