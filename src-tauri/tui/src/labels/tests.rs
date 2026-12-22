use super::{conventional, date_time, initials, relative};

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

#[test]
fn a_date_and_time_read_as_the_gui_words_them_in_english() {
    assert_eq!(date_time(1_796_343_240, 0), "Dec 4, 2026, 12:14 AM");
}

#[test]
fn an_afternoon_time_counts_from_one_pm() {
    assert_eq!(date_time(1_782_911_100, 0), "Jul 1, 2026, 1:05 PM");
}

#[test]
fn noon_is_twelve_pm_on_a_leap_day() {
    assert_eq!(date_time(951_825_600, 0), "Feb 29, 2000, 12:00 PM");
}

#[test]
fn the_offset_moves_the_clock_and_the_day() {
    assert_eq!(date_time(1_796_343_240, -60), "Dec 3, 2026, 11:14 PM");
}

#[test]
fn a_time_before_the_epoch_reads_back_to_its_day() {
    assert_eq!(date_time(-60, 0), "Dec 31, 1969, 11:59 PM");
}

#[test]
fn a_zero_timestamp_has_no_date() {
    assert_eq!(date_time(0, 0), "");
}
