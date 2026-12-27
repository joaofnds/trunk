use std::collections::HashMap;

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use crate::reviewdb::minted::Provenance;
use crate::reviewdb::stale::checkout::SnapshotStanding;

#[expect(
    clippy::unnecessary_wraps,
    reason = "stands in for a read that can fail"
)]
pub(super) fn no_file(_: &str) -> Result<Option<String>, TrunkError> {
    Ok(None)
}

/// Each oid carries its own standing, because two adjacent lists of oids are
/// transposable, and swapping the superseded and collected ones leaves every test here
/// green.
pub(super) fn standing_where(
    table: &[(char, SnapshotStanding)],
) -> impl Fn(CommitId, Provenance, Option<&str>) -> Result<SnapshotStanding, TrunkError> {
    let table: HashMap<CommitId, SnapshotStanding> = table
        .iter()
        .map(|&(commit, standing)| (CommitId::repeating(commit), standing))
        .collect();

    move |oid: CommitId, _: Provenance, _: Option<&str>| {
        Ok(table
            .get(&oid)
            .copied()
            .unwrap_or(SnapshotStanding::NotASnapshot))
    }
}
