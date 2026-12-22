//! Capture the current working tree as a REAL but DANGLING commit so it can be reviewed
//! exactly like a hand-picked commit.
//!
//! The snapshot commit's own tree is the working tree (staged + unstaged +
//! untracked-not-ignored); its parent is HEAD. The existing review pipeline then
//! resolves `Side::Old` against the parent tree (= HEAD) and `Side::New` against the
//! snapshot tree (= working tree) — precisely "before vs after" for uncommitted work,
//! with no new Source/Side variant.

use std::path::Path;
use trunk_git::diff::is_head_unborn;
use trunk_git::error::TrunkError;

/// Build the current working-tree TREE (staged + unstaged + untracked-not-ignored)
/// and write it to the ODB, returning its Oid — WITHOUT creating a commit and
/// WITHOUT persisting the on-disk `.git/index`.
///
/// No-clobber rationale: the working tree is captured through a THROWAWAY index
/// built with `git2::Index::new()` + `repo.set_index(..)`. `set_index` only
/// associates the in-memory index with the repo so `add_all` can resolve the
/// workdir; `write_tree_to` only writes tree objects to the ODB. Neither calls
/// `index.write()` — the ONLY call that persists `.git/index` to disk. We never
/// call `index.write()`, so the user's real index is byte-for-byte untouched.
///
/// Deterministic by construction: two calls on an unchanged workdir produce the
/// same tree content → the same Oid. This is what lets `decide_snapshot` reuse a
/// prior snapshot whose commit tree equals the current workdir tree.
///
/// # Errors
///
/// Returns the git error when the in-memory index will not build or the tree
/// will not write to the object database.
pub fn workdir_tree_oid(repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
    // 1. Associate an EMPTY in-memory index with the repo. Starting from empty +
    //    add_all("*") captures the full current workdir (staged + unstaged +
    //    untracked-not-ignored) in one shot, independent of what is staged.
    let mut idx = git2::Index::new()?;
    repo.set_index(&mut idx)?;

    // 2. Re-fetch the now-associated index and add the whole workdir.
    //    IndexAddOption::DEFAULT respects .gitignore: it includes
    //    untracked-but-not-ignored files and excludes ignored ones (identical to
    //    the shipped call in `commands::staging::stage_all_inner`). NEVER call idx.write().
    let mut idx = repo.index()?;
    idx.add_all(std::iter::once(&"*"), git2::IndexAddOption::DEFAULT, None)?;

    // 3. Write the tree objects to the ODB (does NOT persist the on-disk index).
    Ok(idx.write_tree_to(repo)?)
}

/// Build the current working-tree tree without writing or freshening objects
/// in the repository's on-disk object database.
///
/// A dedicated repository handle is required because `set_odb` replaces that
/// handle's object database. The replacement contains only a memory pack: a
/// disk backend or alternate would let libgit2 freshen objects on disk while
/// answering this read.
///
/// # Errors
///
/// Returns the git error when the repository, memory object database, index, or
/// tree cannot be prepared.
pub fn in_memory_workdir_tree_oid(repo_path: &Path) -> Result<git2::Oid, TrunkError> {
    let repo = git2::Repository::open(repo_path)?;
    let odb = git2::Odb::new()?;
    let _memory = odb.add_new_mempack_backend(1_000)?;
    repo.set_odb(&odb)?;

    workdir_tree_oid(&repo)
}

/// Whether the real on-disk index has the same entries as `tree`.
///
/// The comparison itself writes no tree object. A conflicted index cannot
/// establish equality even if its stage-zero entries happen to match.
///
/// # Errors
///
/// Returns the git error when the index or diff cannot be read.
pub fn tree_matches_index(
    repo: &git2::Repository,
    tree: &git2::Tree<'_>,
) -> Result<bool, TrunkError> {
    let index = repo.index()?;
    if index.has_conflicts() {
        return Ok(false);
    }

    let mut options = git2::DiffOptions::new();
    let diff = repo.diff_tree_to_index(Some(tree), Some(&index), Some(&mut options))?;

    Ok(diff.deltas().len() == 0)
}

/// Build the STAGED (index) tree and write it to the ODB, returning its Oid.
///
/// Unlike `workdir_tree_oid` this captures ONLY what's staged (HEAD→index): a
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotKind {
    Workdir,
    Index,
}

impl SnapshotKind {
    fn tree_oid(self, repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
        match self {
            Self::Workdir => workdir_tree_oid(repo),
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

/// Get-or-create a review snapshot for a session.
///
/// The reuse-vs-create decision in a pure, unit-testable surface — mirrors the
/// `validate_range` / `compute_range_oids` pattern: takes `&Repository`, no
/// Tauri state.
///
/// Returns `(oid, created)`:
/// - When `prior` is `Some` and its COMMIT TREE equals the current tree for `kind`,
///   nothing changed → reuse, `(prior, false)`. The comparison is tree-vs-tree:
///   `kind.tree_oid(repo)` against `repo.find_commit(prior)?.tree_id()`. `prior` is
///   a COMMIT oid, never compared against the tree oid directly.
/// - Otherwise (changed tree, `prior` is `None`, or the repository no longer
///   holds `prior`, as after a gc or a rebuild at the same path) create a fresh
///   snapshot commit → `(new_oid, true)`.
///
/// # Errors
///
/// Returns the git error when the current tree will not build, `prior` is
/// present and will not read, or a fresh snapshot will not write.
pub fn decide_snapshot(
    repo: &git2::Repository,
    kind: SnapshotKind,
    prior: Option<git2::Oid>,
) -> Result<(git2::Oid, bool), TrunkError> {
    let current_tree = kind.tree_oid(repo)?;
    if let Some(prior_oid) = prior {
        match repo.find_commit(prior_oid) {
            Ok(commit) if commit.tree_id() == current_tree => return Ok((prior_oid, false)),
            Ok(_) => {}
            Err(absent) if absent.code() == git2::ErrorCode::NotFound => {}
            Err(unreadable) => return Err(unreadable.into()),
        }
    }
    let new_oid = snapshot(repo, kind)?;
    Ok((new_oid, true))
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

/// Workdir convenience wrapper (the original entry point; kept for existing
/// callers and tests).
///
/// # Errors
///
/// Returns whatever `snapshot` returns for `SnapshotKind::Workdir`.
pub fn snapshot_working_tree(repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
    snapshot(repo, SnapshotKind::Workdir)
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
