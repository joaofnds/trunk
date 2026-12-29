//! A rebase or an amend leaves the original commit off every ref, so a review on it would
//! disappear from the graph. A thread moves to the one captured commit that replaced it.
//!
//! Whether the thread's own code changed is always decided against the commit it was
//! written on, kept as the `from` side of its first follow, never against the one it last
//! followed to. A pull undone with `git reset --keep` then finds the code unchanged
//! again.

mod lines;
mod replacement;
mod superseded;
mod thread;

pub(crate) use superseded::bring_threads;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::BuildHasher;
use std::path::Path;
use std::sync::Arc;

use git2::{Oid, Repository};
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::CommitFacts;

use crate::reviewdb::Store;
use crate::reviewdb::commits::Rewrite;
use crate::reviewdb::follows::{self, AnchoredThread, References};
use lines::Replaced;
use replacement::replacement;

/// `captured` is the full graph capture, before ref visibility, so hiding a branch never
/// looks like a rewrite.
///
/// `still_current` is asked inside the write transaction, so a caller whose capture a
/// newer one replaced between the read and the write moves nothing.
///
/// # Errors
///
/// Returns the git error when a commit the repository holds will not read or
/// diff, and the `SQLite` error when the read or the write fails.
pub fn follow_while<S: BuildHasher>(
    store: &Store,
    repo_path: &Path,
    repo: &Repository,
    captured: &HashMap<Oid, Arc<CommitFacts>, S>,
    now: i64,
    still_current: impl FnOnce() -> bool,
) -> Result<usize, TrunkError> {
    let named = store.read(|connection| References::read(connection, repo_path))?;
    let mut on_commit = by_commit(named.threads);
    let mut moves = Vec::new();
    let mut rewrites = Vec::new();

    for left in left_the_graph(&named.oids, &on_commit, captured) {
        let Some(commit) = commit::find(repo, left)? else {
            continue;
        };

        let provenance = named.snapshots.provenance(left.into());
        if provenance.names_a_snapshot(&commit) {
            continue;
        }

        let Some(replacement) = replacement(repo, &commit, captured)? else {
            continue;
        };

        let replacement = repo.find_commit(replacement)?;
        let replaced = Replaced {
            original: &commit,
            replacement: &replacement,
        };
        for thread in on_commit.remove(&left).unwrap_or_default() {
            moves.push(thread::carry(repo, replaced, thread)?);
        }
        rewrites.push(Rewrite {
            from: left.into(),
            to: replacement.id().into(),
            subject: commit::summary(&replacement),
        });
    }

    if rewrites.is_empty() {
        return Ok(0);
    }

    store.write_if(
        |transaction| {
            if !still_current() {
                return Ok(0);
            }

            follows::apply(transaction, repo_path, &moves, &rewrites, now)
        },
        |moved| *moved > 0,
    )
}

fn by_commit(threads: Vec<AnchoredThread>) -> BTreeMap<Oid, Vec<AnchoredThread>> {
    let mut grouped: BTreeMap<Oid, Vec<AnchoredThread>> = BTreeMap::new();
    for thread in threads {
        grouped
            .entry(thread.commit_oid.oid())
            .or_default()
            .push(thread);
    }

    grouped
}

/// In oid order, so a run is deterministic.
fn left_the_graph<S: BuildHasher>(
    oids: &[CommitId],
    on_commit: &BTreeMap<Oid, Vec<AnchoredThread>>,
    captured: &HashMap<Oid, Arc<CommitFacts>, S>,
) -> BTreeSet<Oid> {
    oids.iter()
        .map(|oid| oid.oid())
        .chain(on_commit.keys().copied())
        .filter(|oid| !captured.contains_key(oid))
        .collect()
}

#[cfg(test)]
mod tests;
