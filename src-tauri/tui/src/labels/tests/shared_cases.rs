use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimeCases {
    pub(super) relative: Vec<RelativeCase>,
    pub(super) date_time: Vec<DateTimeCase>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RelativeCase {
    pub(super) seconds_ago: i64,
    pub(super) label: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct DateTimeCase {
    pub(super) timestamp: i64,
    pub(super) label: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct InitialsCase {
    pub(super) name: String,
    pub(super) initials: String,
}

#[derive(Deserialize)]
pub(super) struct PrefixCases {
    pub(super) summaries: Vec<SummaryCase>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SummaryCase {
    pub(super) summary: String,
    pub(super) parsed: Option<ParsedSummary>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ParsedSummary {
    pub(super) prefix: String,
    pub(super) scope: String,
    pub(super) bang: String,
    pub(super) rest: String,
}

pub(super) fn time_cases() -> TimeCases {
    serde_json::from_str(include_str!(
        "../../../../../src/lib/relative-time-cases.json"
    ))
    .unwrap()
}
