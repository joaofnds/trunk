//! The uncommitted changes as a commit no branch reaches, so a review reads them the way
//! it reads any commit: HEAD is its parent and the old side, its own tree the new one.

use crate::working_files;
use serde::Deserialize;
use trunk_git::commit;
use trunk_git::error::TrunkError;
use trunk_git::head;
use ts_rs::TS;

/// Whether `index` has the same entries as `tree`.
///
/// The comparison itself writes no tree object. A conflicted index cannot
/// establish equality even if its stage-zero entries happen to match.
///
/// # Errors
///
/// Returns the git error when the diff cannot be read.
pub fn index_holds(
    repo: &git2::Repository,
    index: &git2::Index,
    tree: &git2::Tree<'_>,
) -> Result<bool, TrunkError> {
    if index.has_conflicts() {
        return Ok(false);
    }

    let diff = repo.diff_tree_to_index(Some(tree), Some(index), None)?;

    Ok(diff.deltas().len() == 0)
}

/// The tree of what is staged. The index file stays as it is.
///
/// # Errors
///
/// Returns the git error when the index will not read or the tree will not
/// write to the object database.
pub(crate) fn index_tree_oid(repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
    Ok(repo.index()?.write_tree()?)
}

/// Which uncommitted changes a snapshot holds: the working tree's, or the staged ones
/// alone, whose lines sit elsewhere in a file staged in part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum SnapshotKind {
    Workdir,
    Index,
}

impl SnapshotKind {
    fn tree_oid(self, repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
        match self {
            Self::Workdir => working_files::write_tree(repo),
            Self::Index => index_tree_oid(repo),
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Workdir => "Uncommitted changes",
            Self::Index => "Staged changes",
        }
    }
}

/// A snapshot of what the repository holds now for `kind`: `prior` when its tree is still
/// the current one, else a new commit, as when git collected `prior`.
///
/// # Errors
///
/// Returns the git error when the current tree will not build, `prior` will not read, or
/// a new snapshot will not write.
pub(crate) fn current(
    repo: &git2::Repository,
    kind: SnapshotKind,
    prior: Option<git2::Oid>,
) -> Result<git2::Oid, TrunkError> {
    let tree = kind.tree_oid(repo)?;
    if let Some(prior) = prior
        && commit::find(repo, prior)?.is_some_and(|kept| kept.tree_id() == tree)
    {
        return Ok(prior);
    }

    commit_tree(repo, kind, tree)
}

/// A new commit of the tree for `kind`, on top of HEAD when there is one. No ref holds it
/// until [`keep_snapshot_ref`] does.
///
/// # Errors
///
/// Returns the git error when the tree will not build, HEAD will not read, or
/// the commit will not write.
pub fn snapshot(repo: &git2::Repository, kind: SnapshotKind) -> Result<git2::Oid, TrunkError> {
    commit_tree(repo, kind, kind.tree_oid(repo)?)
}

fn commit_tree(
    repo: &git2::Repository,
    kind: SnapshotKind,
    tree: git2::Oid,
) -> Result<git2::Oid, TrunkError> {
    let tree = repo.find_tree(tree)?;
    let head = head::commit(repo)?;
    let parents: Vec<&git2::Commit> = head.iter().collect();
    let author = snapshot_signature()?;

    Ok(repo.commit(None, &author, &author, kind.label(), &tree, &parents)?)
}

/// The author every snapshot commit carries. Its time is fixed, since the pins rely on
/// the same tree, parent and kind giving the same oid again.
fn snapshot_signature() -> Result<git2::Signature<'static>, TrunkError> {
    Ok(git2::Signature::new(
        SNAPSHOT_AUTHOR_NAME,
        SNAPSHOT_AUTHOR_EMAIL,
        &git2::Time::new(0, 0),
    )?)
}

/// The author name and address `snapshot` stamps on every snapshot commit. Any
/// commit can claim them, which is why Trunk keeps its own mint record
/// (`reviewdb::minted`) and reads them only for an oid named before that record
/// existed. Changing them changes every snapshot oid.
const SNAPSHOT_AUTHOR_NAME: &str = "Trunk";
const SNAPSHOT_AUTHOR_EMAIL: &str = "review@trunk.local";

/// Whether `commit` carries the author every snapshot carries.
///
/// Proof of nothing, since git lets a commit claim any author. It decides only
/// for an oid a thread or draft named before Trunk recorded what it minted
/// (`reviewdb::minted::Provenance::Legacy`), where nothing better survives.
pub(crate) fn carries_snapshot_author(commit: &git2::Commit<'_>) -> bool {
    let author = commit.author();

    author.email() == Ok(SNAPSHOT_AUTHOR_EMAIL)
        && author.name() == Ok(SNAPSHOT_AUTHOR_NAME)
        && author.when().seconds() == 0
}

/// Where the refs that keep snapshots from `git gc` are. It is outside the heads, remotes
/// and tags, so the graph never draws them.
pub(crate) const SNAPSHOT_REF_PREFIX: &str = "refs/trunk/review-snapshots/";

/// Keeps a snapshot, and the comments anchored to it, from `git gc`.
///
/// # Errors
///
/// Returns the git error when the ref will not write.
pub fn keep_snapshot_ref(repo: &git2::Repository, oid: git2::Oid) -> Result<(), TrunkError> {
    let name = format!("{SNAPSHOT_REF_PREFIX}{oid}");
    repo.reference(&name, oid, true, "trunk working-tree review snapshot")?;
    Ok(())
}

/// Every snapshot this repository keeps.
///
/// # Errors
///
/// Returns the git error when the refs will not enumerate.
pub fn pinned_snapshot_oids(repo: &git2::Repository) -> Result<Vec<git2::Oid>, TrunkError> {
    let refs = repo.references_glob(&format!("{SNAPSHOT_REF_PREFIX}*"))?;

    let mut oids = Vec::new();
    for reference in refs {
        if let Some(target) = reference?.target() {
            oids.push(target);
        }
    }

    Ok(oids)
}

/// Lets `git gc` take a snapshot no thread anchors to any more, which the caller has made
/// sure of.
///
/// # Errors
///
/// Returns the git error when the ref will not read or delete. A missing ref is no error.
pub fn prune_snapshot_ref(repo: &git2::Repository, oid: git2::Oid) -> Result<(), TrunkError> {
    match repo.find_reference(&format!("{SNAPSHOT_REF_PREFIX}{oid}")) {
        Ok(mut kept) => Ok(kept.delete()?),
        Err(absent) if absent.code() == git2::ErrorCode::NotFound => Ok(()),
        Err(unread) => Err(unread.into()),
    }
}

#[cfg(test)]
mod tests;
