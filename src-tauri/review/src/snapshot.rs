use crate::working_files;
use serde::Deserialize;
use trunk_git::commit;
use trunk_git::error::TrunkError;
use trunk_git::head;
use ts_rs::TS;

/// Compares one file, or every file where none is named. The comparison itself writes no
/// tree object, and a file in conflict counts as a difference.
///
/// # Errors
///
/// Returns the git error when the diff cannot be read.
pub(crate) fn index_holds(
    repo: &git2::Repository,
    index: &git2::Index,
    tree: &git2::Tree<'_>,
    file_path: Option<&str>,
) -> Result<bool, TrunkError> {
    let mut options = git2::DiffOptions::new();
    if let Some(file_path) = file_path {
        options.pathspec(file_path).disable_pathspec_match(true);
    }

    let diff = repo.diff_tree_to_index(Some(tree), Some(index), Some(&mut options))?;

    Ok(diff.deltas().len() == 0)
}

pub(crate) fn index_tree_oid(repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
    Ok(repo.index()?.write_tree()?)
}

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

    /// Any commit can carry a snapshot's message, so ask only about one already known to be a
    /// snapshot.
    pub(crate) fn of(snapshot: &git2::Commit<'_>) -> Option<Self> {
        [Self::Workdir, Self::Index]
            .into_iter()
            .find(|kind| snapshot.message() == Ok(kind.label()))
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Workdir => "Uncommitted changes",
            Self::Index => "Staged changes",
        }
    }
}

/// No ref holds it until [`keep_snapshot_ref`] does.
///
/// # Errors
///
/// Returns the git error when the tree will not build, HEAD will not read, or
/// the commit will not write.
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

    let tree = repo.find_tree(tree)?;
    let head = head::commit(repo)?;
    let parents: Vec<&git2::Commit> = head.iter().collect();
    let author = snapshot_signature()?;

    Ok(repo.commit(None, &author, &author, kind.label(), &tree, &parents)?)
}

/// The time is fixed, since the pins rely on the same tree, parent and kind giving the
/// same oid again.
fn snapshot_signature() -> Result<git2::Signature<'static>, TrunkError> {
    Ok(git2::Signature::new(
        SNAPSHOT_AUTHOR_NAME,
        SNAPSHOT_AUTHOR_EMAIL,
        &git2::Time::new(0, 0),
    )?)
}

/// Any commit can claim this author, which is why Trunk keeps its own mint record
/// (`reviewdb::minted`). Changing it changes every snapshot oid.
const SNAPSHOT_AUTHOR_NAME: &str = "Trunk";
const SNAPSHOT_AUTHOR_EMAIL: &str = "review@trunk.local";

/// Proof of nothing, since git lets a commit claim any author. It decides only for an oid
/// a thread or draft named before Trunk recorded what it minted
/// (`reviewdb::minted::Provenance::Legacy`), where nothing better survives.
pub(crate) fn carries_snapshot_author(commit: &git2::Commit<'_>) -> bool {
    let author = commit.author();

    author.email() == Ok(SNAPSHOT_AUTHOR_EMAIL)
        && author.name() == Ok(SNAPSHOT_AUTHOR_NAME)
        && author.when().seconds() == 0
}

/// Outside the heads, remotes and tags, so the graph never draws them.
pub(crate) const SNAPSHOT_REF_PREFIX: &str = "refs/trunk/review-snapshots/";

/// # Errors
///
/// Returns the git error when the ref will not write.
pub(crate) fn keep_snapshot_ref(repo: &git2::Repository, oid: git2::Oid) -> Result<(), TrunkError> {
    let name = format!("{SNAPSHOT_REF_PREFIX}{oid}");
    repo.reference(&name, oid, true, "trunk working-tree review snapshot")?;

    Ok(())
}

/// # Errors
///
/// Returns the git error when the refs will not enumerate.
pub(crate) fn pinned_snapshot_oids(repo: &git2::Repository) -> Result<Vec<git2::Oid>, TrunkError> {
    let refs = repo.references_glob(&format!("{SNAPSHOT_REF_PREFIX}*"))?;

    let mut oids = Vec::new();
    for reference in refs {
        if let Some(target) = reference?.target() {
            oids.push(target);
        }
    }

    Ok(oids)
}

/// The caller has made sure no thread anchors to the snapshot any more.
///
/// # Errors
///
/// Returns the git error when the ref will not read or delete. A missing ref is no error.
pub(crate) fn prune_snapshot_ref(
    repo: &git2::Repository,
    oid: git2::Oid,
) -> Result<(), TrunkError> {
    match repo.find_reference(&format!("{SNAPSHOT_REF_PREFIX}{oid}")) {
        Ok(mut kept) => Ok(kept.delete()?),
        Err(absent) if absent.code() == git2::ErrorCode::NotFound => Ok(()),
        Err(unread) => Err(unread.into()),
    }
}

#[cfg(test)]
mod tests;
