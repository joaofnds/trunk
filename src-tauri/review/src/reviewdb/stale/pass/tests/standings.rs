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

/// The repository's verdict, as a table pairing each oid with where it stands.
/// Production works this out from the repository.
///
/// Each oid carries its own standing rather than sitting in a positional
/// list, because two adjacent lists of oids are transposable: swapping the
/// superseded and collected ones left every test here green, since both
/// standings mean stale.
pub(super) fn standing_where(
    table: &[(char, SnapshotStanding)],
) -> impl Fn(CommitId, Provenance) -> Result<SnapshotStanding, TrunkError> {
    let table: HashMap<CommitId, SnapshotStanding> = table
        .iter()
        .map(|&(commit, standing)| (CommitId::repeating(commit), standing))
        .collect();

    move |oid: CommitId, _: Provenance| {
        Ok(table
            .get(&oid)
            .copied()
            .unwrap_or(SnapshotStanding::NotASnapshot))
    }
}
