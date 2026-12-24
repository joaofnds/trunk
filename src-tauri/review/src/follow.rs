//! A thread follows its commit through a rewrite.
//!
//! A rebase or amend replaces a commit with a rewritten copy and
//! leaves the original off every ref, so the graph stops drawing it and a review
//! on it disappears. Here a commit a thread names that has left the graph is
//! matched to the one captured commit that replaced it, and the thread moves
//! there with its lines carried to where its code now sits.
//!
//! Whether the thread's own code changed is always decided against the commit it
//! was written on, kept as the `from` side of its first follow, never against the
//! commit it last followed to. A pull undone with `git reset --keep` follows the
//! thread back onto its original commit, and the comparison then finds its code
//! unchanged again.

mod lines;
mod replacement;
mod thread;

use crate::reviewdb::Store;
use crate::reviewdb::commits::Rewrite;
use crate::reviewdb::follows::{self, AnchoredThread, References};
use git2::{Oid, Repository};
use lines::Replaced;
use replacement::replacement;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::BuildHasher;
use std::path::Path;
use std::sync::Arc;
use trunk_git::commit;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::CommitFacts;

/// Move every reference `repo_path`'s reviews make to a commit that has left the
/// graph onto the commit that replaced it, returning how many moved.
///
/// A reference is a thread on the commit, a commit set holding it, or a fix
/// claim naming it.
///
/// `captured` is the full graph capture, before ref visibility, so hiding a
/// branch never looks like a rewrite. A commit the repository no longer holds is
/// skipped: its author cannot be read, and the stale pass marks it as before.
///
/// It writes only while `still_current` holds, which is asked inside the write
/// transaction, so a caller whose capture a newer one replaced between the read
/// and the write moves nothing.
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
    let named = store.read(|conn| References::read(conn, repo_path))?;
    let mut on_commit = by_commit(named.threads);
    let mut moves = Vec::new();
    let mut rewrites = Vec::new();

    for left in left_the_graph(&named.oids, &on_commit, captured) {
        let Some(commit) = commit::find(repo, left)? else {
            continue;
        };

        let provenance = named.snapshots.provenance(&left.to_string());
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
            from: left.to_string(),
            to: replacement.id().to_string(),
            subject: replacement
                .summary()
                .ok()
                .flatten()
                .unwrap_or("")
                .to_owned(),
        });
    }

    store.write_if(
        |tx| {
            if !still_current() {
                return Ok(0);
            }

            follows::apply(tx, repo_path, &moves, &rewrites, now)
        },
        |moved| *moved > 0,
    )
}

fn by_commit(threads: Vec<AnchoredThread>) -> BTreeMap<Oid, Vec<AnchoredThread>> {
    let mut grouped: BTreeMap<Oid, Vec<AnchoredThread>> = BTreeMap::new();
    for thread in threads {
        if let Ok(oid) = Oid::from_str(&thread.commit_oid) {
            grouped.entry(oid).or_default().push(thread);
        }
    }

    grouped
}

/// Every named commit the capture does not hold, in oid order so a run is
/// deterministic.
fn left_the_graph<S: BuildHasher>(
    oids: &[String],
    on_commit: &BTreeMap<Oid, Vec<AnchoredThread>>,
    captured: &HashMap<Oid, Arc<CommitFacts>, S>,
) -> BTreeSet<Oid> {
    oids.iter()
        .filter_map(|oid| Oid::from_str(oid).ok())
        .chain(on_commit.keys().copied())
        .filter(|oid| !captured.contains_key(oid))
        .collect()
}
