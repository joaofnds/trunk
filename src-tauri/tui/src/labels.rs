//! Short labels the graph's columns show, read and worded as the GUI does
//! (`src/lib/relative-time.ts`, `src/lib/initials.ts` and `src/lib/commit-prefix.ts` in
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
mod tests {
    use super::{conventional, initials, relative};

    const NOW_MINUTE: i64 = 1_000_000;

    macro_rules! relative_cases {
        ($($name:ident: $minutes_ago:expr => $label:expr,)*) => {$(
            #[test]
            fn $name() {
                let timestamp = (NOW_MINUTE - $minutes_ago) * 60;

                assert_eq!(relative(timestamp, NOW_MINUTE), $label);
            }
        )*};
    }

    relative_cases! {
        the_current_minute_is_just_now: 0 => "just now",
        under_an_hour_counts_minutes: 59 => "59m ago",
        under_a_day_counts_hours: 60 * 23 + 59 => "23h ago",
        under_thirty_days_counts_days: 60 * 24 * 29 => "29d ago",
        under_a_year_counts_months: 60 * 24 * 30 * 3 => "3mo ago",
        a_year_or_more_counts_years: 525_600 * 2 => "2y ago",
        a_future_timestamp_is_just_now: -5 => "just now",
        an_hour_is_an_hour: 60 => "1h ago",
        a_day_is_a_day: 1_440 => "1d ago",
        thirty_days_are_a_month: 43_200 => "1mo ago",
        three_hundred_sixty_five_days_are_a_year: 525_600 => "1y ago",
    }

    #[test]
    fn a_zero_timestamp_has_no_label() {
        assert_eq!(relative(0, NOW_MINUTE), "");
    }

    #[test]
    fn initials_take_the_first_and_last_words() {
        assert_eq!(initials("  João  Fernandes "), "JF");
    }

    #[test]
    fn a_single_word_gives_one_initial() {
        assert_eq!(initials("ada"), "A");
    }

    macro_rules! conventional_cases {
        ($($name:ident: $summary:expr => $parsed:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(conventional($summary), $parsed);
            }
        )*};
    }

    conventional_cases! {
        a_bare_type_splits_off_its_text: "feat: add search" => Some(("feat", "feat", "add search")),
        a_scope_stays_in_the_header: "fix(ui): grab the thumb" => Some(("fix", "fix(ui)", "grab the thumb")),
        a_breaking_mark_stays_in_the_header: "feat(api)!: drop v1" => Some(("feat", "feat(api)!", "drop v1")),
        a_summary_without_a_colon_is_not_conventional: "Merge branch 'x' into main" => None,
        words_before_the_colon_are_not_a_type: "On main: WIP" => None,
        an_empty_scope_is_not_a_scope: "feat(): nothing" => None,
        a_colon_inside_the_scope_stays_in_the_header: "feat(a:b): x" => Some(("feat", "feat(a:b)", "x")),
        a_type_is_ascii_word_characters_only: "ação: x" => None,
    }
}
