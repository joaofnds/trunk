use std::ops::RangeInclusive;
use std::path::Path;

use git2::Oid;
use trunk_git::error::TrunkError;
use trunk_git::history_start::HistoryStart;

use super::ROOM;
use crate::history::blame::remembered::RememberedBlames;
use crate::history::blame::test_blames::{PLAIN, authors};
use crate::history::blame::{BlameQuery, IgnoreLists};

pub(super) fn query(commit: Oid, path: &str, lines: RangeInclusive<u32>) -> BlameQuery {
    BlameQuery {
        start: HistoryStart::new(commit, path),
        lines: vec![lines],
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    }
}

pub(super) async fn authors_of(
    blames: &RememberedBlames,
    dir: &Path,
    query: &BlameQuery,
) -> Result<Vec<(u32, u32, String)>, TrunkError> {
    let blame = blames.blame(dir, query).await?;

    Ok(authors(&blame)
        .into_iter()
        .map(|(line, count, name)| (line, count, name.to_owned()))
        .collect())
}

pub(super) fn credited(runs: &[(u32, u32, &str)]) -> Vec<(u32, u32, String)> {
    runs.iter()
        .map(|&(line, count, name)| (line, count, name.to_owned()))
        .collect()
}

pub(super) async fn having_blamed(dir: &Path, head: Oid) -> RememberedBlames {
    let blames = RememberedBlames::new(ROOM);
    blames
        .blame(dir, &query(head, "retry.ts", 1..=3))
        .await
        .unwrap();

    blames
}

pub(super) async fn blamed_again(
    blames: &RememberedBlames,
    dir: &Path,
    head: Oid,
) -> Vec<(u32, u32, String)> {
    authors_of(blames, dir, &query(head, "retry.ts", 1..=3))
        .await
        .unwrap()
}

/// The authors with neighboring runs of one author joined, since git keeps the
/// runs an ignored commit split apart.
pub(super) fn joined(runs: Vec<(u32, u32, String)>) -> Vec<(u32, u32, String)> {
    let mut joined: Vec<(u32, u32, String)> = Vec::new();
    for (line, count, name) in runs {
        match joined.last_mut() {
            Some(last) if last.2 == name => last.1 += count,
            _ => joined.push((line, count, name)),
        }
    }

    joined
}
