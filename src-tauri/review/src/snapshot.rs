//! Capture the current working tree as a REAL but DANGLING commit so it can be reviewed
//! exactly like a hand-picked commit.
//!
//! The snapshot commit's own tree is the working tree (staged + unstaged +
//! untracked-not-ignored); its parent is HEAD. The existing review pipeline then
//! resolves `Side::Old` against the parent tree (= HEAD) and `Side::New` against the
//! snapshot tree (= working tree) — precisely "before vs after" for uncommitted work,
//! with no new Source/Side variant.

use crate::working_files;
use serde::Deserialize;
use trunk_git::commit;
use trunk_git::diff::is_head_unborn;
use trunk_git::error::TrunkError;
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

/// Build the STAGED (index) tree and write it to the ODB, returning its Oid.
///
/// Unlike `working_files::write_tree` this captures ONLY what's staged (HEAD→index): a
/// staged-diff comment's New side is the *index*, so it must anchor against the
/// index tree (not the working tree — for a partially-staged file those line
/// numbers diverge). `repo.index().write_tree()` writes a tree object from the
/// current on-disk index WITHOUT modifying the index file.
///
/// # Errors
///
/// Returns the git error when the index will not read or the tree will not
/// write to the object database.
pub fn index_tree_oid(repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
    Ok(repo.index()?.write_tree()?)
}

/// Which tree a review snapshot captures. `Workdir` = HEAD→working tree (the
/// unstaged diff's New side); `Index` = HEAD→index (the staged diff's New side).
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
pub fn current(
    repo: &git2::Repository,
    kind: SnapshotKind,
    prior: Option<git2::Oid>,
) -> Result<git2::Oid, TrunkError> {
    let current_tree = kind.tree_oid(repo)?;
    if let Some(prior) = prior
        && commit::find(repo, prior)?.is_some_and(|kept| kept.tree_id() == current_tree)
    {
        return Ok(prior);
    }

    snapshot(repo, kind)
}

/// Snapshot the tree for `kind` into a dangling commit (parent = HEAD) and return
/// its Oid. Builds the tree via the kind's tree fn (neither persists the real
/// `.git/index`) then commits it parent = HEAD.
///
/// # Errors
///
/// Returns the git error when the tree will not build, HEAD will not read, or
/// the commit will not write.
pub fn snapshot(repo: &git2::Repository, kind: SnapshotKind) -> Result<git2::Oid, TrunkError> {
    // 1–3. Build the target tree (no idx.write(), real index untouched).
    let tree = repo.find_tree(kind.tree_oid(repo)?)?;

    // 4. Resolve the parent: HEAD's commit, or none when HEAD is unborn (a fresh
    //    repo with zero commits still snapshots fine — a parent-less commit).
    let head_commit = if is_head_unborn(repo) {
        None
    } else {
        Some(repo.head()?.peel_to_commit()?)
    };
    let parents: Vec<&git2::Commit> = head_commit.iter().collect();

    // 5. Descriptive message only — the snapshot is tracked by OID in the session
    //    field, never by parsing this string. The signature time is fixed, not the
    //    clock: the pin design (reviewdb::pins) relies on a reverted tree handing
    //    out the same oid again, so the oid must be a function of tree, parent,
    //    and kind alone. A wall-clock signature broke that at every second
    //    boundary.
    let sig = snapshot_signature()?;
    let msg = kind.label();

    // 6. `None` target ref => the commit is created dangling. The session command
    //    (ensure_review_snapshot) then pins it via keep_snapshot_ref so gc can't
    //    prune a snapshot that still has comments anchored to it.
    let oid = repo.commit(None, &sig, &sig, msg, &tree, &parents)?;
    Ok(oid)
}

/// The author every snapshot commit carries. Fixed, never the clock, for the
/// reason `snapshot` gives: the oid must be a function of tree, parent and kind
/// alone.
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

/// Ref namespace that pins working-tree review snapshots so `git gc` can't prune them.
/// Deliberately NOT under refs/heads|remotes|tags, so these keepalive refs stay out of
/// the branch/commit graph.
pub const SNAPSHOT_REF_PREFIX: &str = "refs/trunk/review-snapshots/";

/// Pin a snapshot commit with a keepalive ref.
///
/// Without it the snapshot is a dangling commit that gc prunes, silently orphaning
/// every comment anchored to it. Named by the oid so re-pinning a reused snapshot is
/// idempotent; `force = true` tolerates an already-present ref.
///
/// # Errors
///
/// Returns the git error when the ref will not write.
pub fn keep_snapshot_ref(repo: &git2::Repository, oid: git2::Oid) -> Result<(), TrunkError> {
    let name = format!("{SNAPSHOT_REF_PREFIX}{oid}");
    repo.reference(&name, oid, true, "trunk working-tree review snapshot")?;
    Ok(())
}

/// Every snapshot oid this repo currently pins.
///
/// Read from each ref's target, not parsed out of its name. The two agree by
/// `keep_snapshot_ref`'s construction, but nothing enforces that, and a name
/// that is not a valid oid would otherwise have to be parsed and could fail.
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

/// Drop the keepalive ref for one specific superseded snapshot oid (D8).
///
/// Named pruning, not glob-based: `refs/trunk/review-snapshots/` holds the
/// two CURRENT pins, one per kind, plus superseded pins threads still anchor
/// to, so deleting only the ref this call names is what leaves every other
/// pin untouched. The caller decides whether a superseded pin may go — this
/// function must never be reached for a snapshot a thread still anchors to
/// (`keep_snapshot_ref`'s contract; the gate lives at the call site, which
/// holds the review store). A missing ref is not an error — pruning is
/// idempotent, same as `keep_snapshot_ref`.
///
/// # Errors
///
/// Returns the git error when the ref exists but will not delete. A missing ref
/// is not an error.
pub fn prune_snapshot_ref(repo: &git2::Repository, oid: git2::Oid) -> Result<(), TrunkError> {
    let name = format!("{SNAPSHOT_REF_PREFIX}{oid}");
    if let Ok(mut reference) = repo.find_reference(&name) {
        reference.delete()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
