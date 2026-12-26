use std::ops::RangeInclusive;
use std::path::Path;

use trunk_git::error::TrunkError;
use trunk_git::line_origin::OriginOptions;
use trunk_git::shown_file::ShownFile;

use crate::history::blame::line_credit::{CreditQuery, LineCredits, RunSource, credit};
use crate::history::blame::{Detection, IgnoreLists, RememberedBlames};
use crate::history::shown_lines::ShownLines;

pub(super) fn query(shown: ShownFile, path: &str, lines: RangeInclusive<u32>) -> CreditQuery {
    CreditQuery {
        shown: ShownLines {
            shown,
            path: path.into(),
            lines: lines.try_into().unwrap(),
            shown_id: None,
            origin: OriginOptions {
                ignore_whitespace: false,
            },
        },
        ignore_lists: IgnoreLists::Applied,
        detection: Detection {
            ignore_whitespace: false,
            moves: false,
            copies: false,
        },
    }
}

pub(super) async fn credits(dir: &Path, query: &CreditQuery) -> Result<LineCredits, TrunkError> {
    match query.shown.origins(dir)? {
        Ok(origins) => credit(&RememberedBlames::default(), dir, query, origins).await,
        Err(reason) => Ok(LineCredits::Refused { reason }),
    }
}

pub(super) fn authors(credits: &LineCredits) -> Vec<(u32, u32, String)> {
    let LineCredits::Credited { runs, commits } = credits else {
        panic!("refused: {credits:?}");
    };

    runs.iter()
        .map(|run| {
            let who = match &run.source {
                RunSource::Committed(lines) => commits[&lines.commit].author_name.clone(),
                RunSource::Uncommitted { change } => format!("{change:?}"),
            };
            (run.line, run.count, who)
        })
        .collect()
}
