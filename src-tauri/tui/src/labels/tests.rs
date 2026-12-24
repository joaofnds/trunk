use std::time::Duration;

use serde::Deserialize;

use super::{conventional, date_time, initials, relative};
use crate::clock::Minute;
use crate::gui_cases::assert_each;

const NOW: Duration = Duration::from_mins(1_000_000);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimeCases {
    relative: Vec<RelativeCase>,
    date_time: Vec<DateTimeCase>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RelativeCase {
    seconds_ago: i64,
    label: String,
}

#[derive(Debug, Deserialize)]
struct DateTimeCase {
    timestamp: i64,
    label: String,
}

#[derive(Debug, Deserialize)]
struct InitialsCase {
    name: String,
    initials: String,
}

#[derive(Deserialize)]
struct PrefixCases {
    summaries: Vec<SummaryCase>,
}

#[derive(Debug, Deserialize)]
struct SummaryCase {
    summary: String,
    parsed: Option<ParsedSummary>,
}

#[derive(Debug, Deserialize)]
struct ParsedSummary {
    prefix: String,
    scope: String,
    bang: String,
    rest: String,
}

fn time_cases() -> TimeCases {
    serde_json::from_str(include_str!("../../../../src/lib/relative-time-cases.json")).unwrap()
}

#[test]
fn an_age_reads_as_in_the_gui() {
    assert_each(&time_cases().relative, |case| {
        let timestamp = i64::try_from(NOW.as_secs()).unwrap() - case.seconds_ago;
        (relative(timestamp, Minute::of(NOW)), case.label.clone())
    });
}

#[test]
fn a_zero_timestamp_has_no_label() {
    assert_eq!(relative(0, Minute::of(NOW)), "");
}

#[test]
fn a_date_and_time_read_as_the_gui_words_them_in_english() {
    assert_each(&time_cases().date_time, |case| {
        (date_time(case.timestamp, 0), case.label.clone())
    });
}

#[test]
fn the_offset_moves_the_clock_and_the_day() {
    assert_eq!(date_time(1_796_343_240, -60), "Dec 3, 2026, 11:14 PM");
}

#[test]
fn a_persons_initials_are_the_guis() {
    let cases: Vec<InitialsCase> =
        serde_json::from_str(include_str!("../../../../src/lib/initials-cases.json")).unwrap();

    assert_each(&cases, |case| (initials(&case.name), case.initials.clone()));
}

#[test]
fn a_summary_splits_where_the_gui_splits_it() {
    let PrefixCases { summaries } = serde_json::from_str(include_str!(
        "../../../../src/lib/staging/commit-prefix-cases.json"
    ))
    .unwrap();

    assert_each(&summaries, |case| {
        let split = conventional(&case.summary)
            .map(|(kind, header, rest)| (kind.to_owned(), header.to_owned(), rest.to_owned()));
        let expected = case.parsed.as_ref().map(|parsed| {
            let header = format!("{}{}{}", parsed.prefix, parsed.scope, parsed.bang);
            (parsed.prefix.clone(), header, parsed.rest.clone())
        });
        (split, expected)
    });
}
