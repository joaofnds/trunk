use crate::commands::history::commit_stats::StatsRange;
use crate::commands::history::fixture::revision_of;
use crate::state::PublishedGraphs;

pub(super) fn first_row(cache: &PublishedGraphs) -> StatsRange {
    StatsRange {
        offset: 0,
        count: 1,
        revision: revision_of(cache),
    }
}
