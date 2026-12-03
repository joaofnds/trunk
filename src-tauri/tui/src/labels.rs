//! Short labels the graph's columns show, worded as the GUI words them
//! (`src/lib/relative-time.ts` and `src/lib/initials.ts` in the trunk repository).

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

#[cfg(test)]
mod tests {
    use super::{initials, relative};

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
}
