//! Every git2 read of the commit-graph pipeline, into the plain data the later stages take.

mod commit_memo;
pub(crate) mod grafts;
mod stashes;
mod walk_order;

use std::sync::Arc;

pub use commit_memo::CommitMemo;
use commit_memo::{WalkedCommit, WalkedCommits};
use stashes::Stashes;
use walk_order::walk_order;

use crate::error::TrunkError;
use crate::graph_input::{CommitFacts, GraphSource};
#[cfg(any(test, feature = "test-util"))]
use crate::graph_input::{GraphSnapshot, RefVisibility};
use crate::head;
use crate::oid_map::OidMap;
use crate::placement::PlacementInput;
use crate::ref_map;
use crate::status;

/// The whole history laid out under `visibility`, together with the capture it came from,
/// which is what the commit cache holds so a later visibility change needs no repository.
///
/// It remembers nothing between calls, so every call is a cold capture, which is what the
/// benches built on it measure. The app captures through `capture_remembering` with the
/// memo its open repository owns, and wraps the result in `GraphSnapshot::new` itself.
///
/// # Errors
///
/// Returns whatever `capture` returns.
#[cfg(any(test, feature = "test-util"))]
pub fn snapshot(
    repo: &mut git2::Repository,
    visibility: &RefVisibility,
) -> Result<GraphSnapshot, TrunkError> {
    Ok(GraphSnapshot::new(capture(repo)?, visibility.clone()))
}

/// `capture_remembering`, with nothing remembered.
///
/// # Errors
///
/// As `capture_remembering`.
#[cfg(any(test, feature = "test-util"))]
pub fn capture(repo: &mut git2::Repository) -> Result<GraphSource, TrunkError> {
    capture_with_worktree_reader(repo, &CommitMemo::default(), status::worktree_dirty)
}

/// Everything one walk reads from the repository, in one pass.
///
/// It parses only the commits `memo` does not hold yet, and leaves it holding what this
/// capture walked. Pass the same memo for every capture of one open repository.
///
/// # Errors
///
/// Returns the git error when a commit the walk reaches or the refs will not read, or when
/// the repository will not open a second handle.
pub fn capture_remembering(
    repo: &mut git2::Repository,
    memo: &CommitMemo,
) -> Result<GraphSource, TrunkError> {
    capture_with_worktree_reader(repo, memo, status::worktree_dirty)
}

/// Capture with a controlled worktree observation for concurrent-input fixtures.
///
/// # Errors
///
/// Returns repository capture errors.
#[cfg(feature = "test-util")]
pub fn capture_with_worktree_observation(
    repo: &mut git2::Repository,
    read_worktree: impl FnOnce(&git2::Repository) -> bool,
) -> Result<GraphSource, TrunkError> {
    capture_with_worktree_reader(repo, &CommitMemo::default(), read_worktree)
}

fn capture_with_worktree_reader(
    repo: &mut git2::Repository,
    memo: &CommitMemo,
    read_worktree: impl FnOnce(&git2::Repository) -> bool,
) -> Result<GraphSource, TrunkError> {
    // The handle the caller opened may parse under older graft files than the memo recalls
    // by, so every commit is parsed through one opened after.
    let recalled = memo.0.recall(repo);
    let objects = git2::Repository::open(repo.path())?;

    let stashes = Stashes::read(repo, &objects)?;
    let head = head::reference(repo)?;
    let ref_map = ref_map::build_ref_map(repo, head.as_ref(), &stashes.all)?;

    // Stashes ride the same walk as the refs, so the topological order places each one
    // above its parent whatever its committer time says.
    let tips = walk_tips(&objects, &stashes.walkable)?;
    let (mut oids, walked) = walk_reading(&objects, &tips, recalled.read())?;
    oids.retain(|oid| !stashes.internals.contains(oid));
    let members: Vec<(git2::Oid, Arc<WalkedCommit>)> = oids
        .iter()
        .map(|oid| (*oid, Arc::clone(&walked[oid])))
        .collect();

    memo.0.keep(repo, recalled, walked);

    // An unborn HEAD leaves `head_tip` None, which is what keeps a fresh repository laying
    // out at all.
    let head_tip = head.and_then(|head| head.target());
    let tracked_upstream = tracked_upstream_oid(repo);
    let parents = parent_map(&objects, &members, [head_tip, tracked_upstream]);

    let commits: OidMap<Arc<CommitFacts>> = members
        .iter()
        .map(|(oid, commit)| (*oid, Arc::clone(&commit.facts)))
        .collect();

    // Only a page member is ever hydrated, and a page is a subset of the walk, so a ref on
    // anything else would only make the captured file bigger.
    let refs = oids
        .iter()
        .filter_map(|oid| ref_map.get(oid).map(|labels| (*oid, labels.clone())))
        .collect();

    // Observe dirtiness once, after collecting graph inputs and before the caller's
    // final ref check. Dirty work yields column 0 to the frontend's WIP row.
    let worktree_dirty = read_worktree(repo);

    Ok(GraphSource {
        placement: PlacementInput {
            oids,
            parents,
            stashes: stashes.oids().collect(),
            head_tip,
            tracked_upstream,
            worktree_dirty,
        },
        commits,
        refs,
        stash_order: stashes.oids().collect(),
    })
}

/// The commits the walk starts from, in the order libgit2's revwalk would be handed them:
/// every branch, remote branch and tag that peels to a commit, then each stash. A symbolic
/// ref that resolves to nothing, and a ref to a tree or a blob, are skipped, as `push_glob`
/// skips them.
fn walk_tips(repo: &git2::Repository, stashes: &[git2::Oid]) -> Result<Vec<git2::Oid>, TrunkError> {
    let skipped = |error: &git2::Error| {
        matches!(
            error.code(),
            git2::ErrorCode::NotFound | git2::ErrorCode::InvalidSpec | git2::ErrorCode::Peel
        )
    };

    let mut tips = Vec::new();
    for glob in ["refs/heads/*", "refs/remotes/*", "refs/tags/*"] {
        for reference in repo.references_glob(glob)? {
            let target = match reference?.resolve() {
                Ok(resolved) => resolved.target(),
                Err(error) if skipped(&error) => continue,
                Err(error) => return Err(error.into()),
            };
            let Some(target) = target else { continue };

            // A ref naming an object the repository lacks fails the walk, as it fails
            // `git log --all`. One naming a tree or a blob is passed over.
            match repo.find_object(target, None)?.peel_to_commit() {
                Ok(commit) => tips.push(commit.id()),
                Err(error) if skipped(&error) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }
    tips.extend_from_slice(stashes);

    Ok(tips)
}

/// The walk from `tips`, with everything it read from each commit. A commit `previous`
/// holds is answered from it, so only the commits it lacks are read from `objects`.
fn walk_reading(
    objects: &git2::Repository,
    tips: &[git2::Oid],
    previous: Option<&WalkedCommits>,
) -> Result<(Vec<git2::Oid>, WalkedCommits), TrunkError> {
    let mut walked = WalkedCommits::default();
    let order = walk_order(tips, |oid| {
        let commit = match previous.and_then(|walked| walked.get(&oid)) {
            Some(commit) => Arc::clone(commit),
            None => WalkedCommit::read(objects, oid)?,
        };
        let read = (commit.parents.clone(), commit.committer_time);
        walked.insert(oid, commit);
        Ok(read)
    })?;

    Ok((order, walked))
}

fn tracked_upstream_oid(repo: &git2::Repository) -> Option<git2::Oid> {
    let head = repo.head().ok()?;
    if !head.is_branch() {
        return None;
    }
    let branch = git2::Branch::wrap(head);
    branch.upstream().ok()?.get().target()
}

/// Every parent list lane assignment can look up: one entry per walk member, plus the
/// first-parent chains above `head_tip` and `tracked_upstream`, which the descents follow
/// past the walk's own edge. A detached HEAD no ref reaches lives entirely in that closure.
fn parent_map(
    repo: &git2::Repository,
    walked: &[(git2::Oid, Arc<WalkedCommit>)],
    seeds: [Option<git2::Oid>; 2],
) -> OidMap<Vec<git2::Oid>> {
    let mut parents: OidMap<Vec<git2::Oid>> = walked
        .iter()
        .map(|(oid, commit)| (*oid, commit.parents.clone()))
        .collect();

    for seed in seeds.into_iter().flatten() {
        let mut current = Some(seed);
        while let Some(oid) = current
            && !parents.contains_key(&oid)
        {
            let Ok(commit) = repo.find_commit(oid) else {
                break;
            };
            let list: Vec<git2::Oid> = commit.parent_ids().collect();
            current = list.first().copied();
            parents.insert(oid, list);
        }
    }

    parents
}

#[cfg(test)]
mod tests;
