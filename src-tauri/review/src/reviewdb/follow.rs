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
mod timeline;

pub use timeline::{Followed, list_for_threads};

use super::commits::Rewrite;
use super::minted::Provenance;
use super::statements::Statements;
use super::{Store, commits, history, repo_key};
use git2::{Commit, Oid, Repository};
use replacement::replacement;
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::Path;
use std::sync::Arc;
use thread::AnchoredThread;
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
/// # Errors
///
/// Returns the git error when a commit the repository holds will not read or
/// diff, and the `SQLite` error when the read or the write fails.
pub fn follow<S: BuildHasher>(
    store: &Store,
    repo_path: &Path,
    repo: &Repository,
    captured: &HashMap<Oid, Arc<CommitFacts>, S>,
    now: i64,
) -> Result<usize, TrunkError> {
    follow_while(store, repo_path, repo, captured, now, || true)
}

/// [`follow`], writing only while `still_current` holds. It is asked inside the
/// write transaction, so a caller whose capture a newer one replaced between
/// the read and the write moves nothing.
///
/// # Errors
///
/// As [`follow`].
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
        let Some(commit) = readable(repo, left)? else {
            continue;
        };

        if named.snapshots.provenance(left).names_a_snapshot(&commit) {
            continue;
        }

        let Some(replacement) = replacement(repo, &commit, captured)? else {
            continue;
        };

        let replacement = repo.find_commit(replacement)?;
        for thread in on_commit.remove(&left).unwrap_or_default() {
            moves.push(thread::carry(repo, &commit, &replacement, thread)?);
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
            let threads = thread::apply(tx, &moves, now)?;
            let others = rewrite_references(tx, repo_path, &rewrites)?;

            Ok(threads + others)
        },
        |moved| *moved > 0,
    )
}

/// Everything a repository's reviews name a commit by, read in one transaction.
struct References {
    threads: Vec<AnchoredThread>,
    /// The commit-set members and fix commits, which carry no lines.
    oids: Vec<String>,
    snapshots: Snapshots,
}

impl References {
    fn read(conn: &Connection, repo_path: &Path) -> Result<Self, TrunkError> {
        Ok(Self {
            threads: thread::on_commits(conn, repo_path)?,
            oids: members_and_fixes(conn, repo_path)?,
            snapshots: Snapshots::read(conn, repo_path)?,
        })
    }
}

/// The oids Trunk's records say may be review snapshots, which never follow.
struct Snapshots {
    minted: HashSet<String>,
    legacy: HashSet<String>,
}

impl Snapshots {
    fn read(conn: &Connection, repo_path: &Path) -> Result<Self, TrunkError> {
        Ok(Self {
            minted: oids(
                conn,
                "SELECT oid FROM minted_snapshots WHERE repo_path = ?1",
                repo_path,
            )?,
            legacy: oids(
                conn,
                "SELECT oid FROM legacy_snapshot_candidates WHERE repo_path = ?1",
                repo_path,
            )?,
        })
    }

    fn provenance(&self, oid: Oid) -> Provenance {
        let oid = oid.to_string();
        Provenance::of(self.minted.contains(&oid), self.legacy.contains(&oid))
    }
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

/// The commit, or `None` when the repository holds no commit for the oid.
fn readable(repo: &Repository, oid: Oid) -> Result<Option<Commit<'_>>, TrunkError> {
    match repo.find_commit(oid) {
        Ok(commit) => Ok(Some(commit)),
        Err(absent) if absent.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(unreadable) => Err(unreadable.into()),
    }
}

/// The commits the repository's commit sets hold and its fix claims name.
fn members_and_fixes(conn: &Connection, repo_path: &Path) -> Result<Vec<String>, TrunkError> {
    let mut oids = commits::in_repo(conn, repo_path)?;
    oids.extend(history::fix_commits_in_repo(conn, repo_path)?);

    Ok(oids)
}

fn oids(conn: &Connection, sql: &str, repo_path: &Path) -> Result<HashSet<String>, TrunkError> {
    let oids = conn.all(sql, [repo_key(repo_path)], |row| row.get(0))?;

    Ok(oids.into_iter().collect())
}

/// Point each commit set and fix claim at the copy.
fn rewrite_references(
    conn: &Connection,
    repo_path: &Path,
    rewrites: &[Rewrite],
) -> Result<usize, TrunkError> {
    let mut changed = 0;
    for rewrite in rewrites {
        changed += commits::replace_in_repo(conn, repo_path, rewrite)?;
        changed += history::replace_fix_commit(conn, repo_path, rewrite)?;
    }

    Ok(changed)
}
