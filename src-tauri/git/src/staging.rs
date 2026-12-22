//! Moving a file's changes between the working tree and the index.

mod discard;
pub use discard::{DiscardBatch, EmptyParent};

use std::collections::HashSet;
use std::hash::BuildHasher;
use std::path::Path;

use git2::{ApplyLocation, Delta, Diff, Index, Patch, Repository};

use crate::diff::{
    DiffRequestOptions, Hunk, Origin, file_index, head_tree, hunks_of, staged_diff,
    unstaged_view_diff,
};
use crate::error::{Code, TrunkError};
use crate::patch::{Direction, partial_patch_text};
use crate::renames::{Sides, paired_diff};
use crate::repository::{display_git_path, index_entry};

/// Stages each path in `file_paths` as the working tree holds it, or its deletion when
/// the working tree holds nothing there, in one index write.
///
/// # Errors
///
/// Returns `bare_repo` for a repository with no working tree, `invalid_path` for a path
/// that names no repository file, `file_conflicted` for a path with a conflict,
/// `io_error` for a path that will not stat, `index_conflict` when staging would drop a
/// path outside the selection from the index, and the git error when the index will not
/// update.
pub fn stage_paths(repo: &Repository, file_paths: &[impl AsRef<[u8]>]) -> Result<(), TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "Cannot stage in a bare repository"))?;
    let paths = selected_paths(file_paths)?;

    change_index(repo, |index| {
        ensure_no_conflicts(index, &paths)?;
        let outside = entries_outside_selection(index, &paths);
        for path in &paths {
            if !present_in_workdir(&workdir.join(path))? {
                index.remove_path(path)?;
                continue;
            }
            // An ordinary directory in place of a tracked file is that
            // file's deletion. libgit2 stages a Git submodule at a directory.
            match index.add_path(path) {
                Err(error) if error.code() == git2::ErrorCode::Directory => {
                    index.remove_path(path)?;
                }
                result => result?,
            }
        }
        if entries_outside_selection(index, &paths) != outside {
            return Err(index_path_conflict());
        }
        Ok(())
    })
}

/// Puts back in the index what HEAD holds for each path in `file_paths`, or leaves the
/// path out on a branch with no commit yet, in one index write.
///
/// # Errors
///
/// Returns `invalid_path` for a path that names no repository file, `file_conflicted`
/// for a path with a conflict, `index_conflict` when restoring would drop another path
/// from the index, and the git error when HEAD or the index will not read or update.
pub fn unstage_paths(repo: &Repository, file_paths: &[impl AsRef<[u8]>]) -> Result<(), TrunkError> {
    let paths = selected_paths(file_paths)?;
    let head = head_tree(repo)?;

    change_index(repo, |index| {
        ensure_no_conflicts(index, &paths)?;
        let Some(head) = &head else {
            for path in &paths {
                index.remove_path(path)?;
            }
            return Ok(());
        };
        let sides = Sides::Index {
            head: Some(head),
            index,
        };
        let staged = paired_diff(repo, sides, &DiffRequestOptions::default())?;
        restore_staged_paths(index, &staged, &paths)
    })
}

/// Puts back in the index what HEAD holds for every staged path, or leaves each out on a
/// branch with no commit yet, in one index write. A conflicted path stays conflicted.
///
/// # Errors
///
/// Returns `index_conflict` when restoring would drop a conflicted path from the index,
/// and the git error when HEAD or the index will not read or update.
pub fn unstage_all(repo: &Repository) -> Result<(), TrunkError> {
    let head = head_tree(repo)?;

    change_index(repo, |index| {
        let staged = repo.diff_tree_to_index(head.as_ref(), Some(index), None)?;
        let paths = staged
            .deltas()
            .filter(|delta| delta.status() != Delta::Conflicted)
            .filter_map(|delta| delta.new_file().path())
            .collect();

        restore_staged_paths(index, &staged, &paths)
    })
}

/// Runs `change` on the index as it is on disk now, so what another git staged since the
/// repository last read it is kept, and writes what it made. A change refused, or not
/// written, leaves the repository's copy of the index as the file on disk is.
fn change_index(
    repo: &Repository,
    change: impl FnOnce(&mut Index) -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    let mut index = repo.index()?;
    index.read(true)?;

    let changed = change(&mut index).and_then(|()| Ok(index.write()?));
    if changed.is_err() {
        index.read(true)?;
    }

    changed
}

/// Git paths are bytes on Unix. Keep that identity at the filesystem and
/// index boundary and reject wire values that cannot name a repository file.
///
/// # Errors
///
/// Returns `invalid_path` for an empty, absolute or parent-relative path, or one holding
/// a NUL.
pub fn git_path(bytes: &[u8]) -> Result<&Path, TrunkError> {
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStrExt;
        Path::new(std::ffi::OsStr::from_bytes(bytes))
    };
    #[cfg(not(unix))]
    let path =
        Path::new(std::str::from_utf8(bytes).map_err(|_| {
            TrunkError::new(Code::InvalidPath, "Invalid filename on this platform")
        })?);
    if bytes.is_empty()
        || bytes.contains(&0)
        || !path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return Err(TrunkError::new(
            Code::InvalidPath,
            "Expected a relative file path",
        ));
    }
    Ok(path)
}

/// Each of `paths` as a path from the repository's root.
///
/// # Errors
///
/// Returns `invalid_path` for one that names no repository file.
pub fn selected_paths(paths: &[impl AsRef<[u8]>]) -> Result<HashSet<&Path>, TrunkError> {
    paths.iter().map(|p| git_path(p.as_ref())).collect()
}

/// Stage and unstage operate on ordinary changes. A conflict which appeared
/// since the list was read goes through the explicit resolution workflow.
///
/// # Errors
///
/// Returns `file_conflicted` naming the first path with a conflict.
pub fn ensure_no_conflicts<S: BuildHasher>(
    index: &git2::Index,
    paths: &HashSet<&Path, S>,
) -> Result<(), TrunkError> {
    for path in paths {
        if (1..=3).any(|stage| index.get_path(path, stage).is_some()) {
            return Err(TrunkError::new(
                Code::FileConflicted,
                format!(
                    "{} now has a conflict. Resolve it from Conflicted files.",
                    display_git_path(path.as_os_str().as_encoded_bytes()).0
                ),
            ));
        }
    }
    Ok(())
}

/// Adding a file can implicitly evict an ancestor or its descendants from the
/// index. Other entries can only disappear during this operation. Count the
/// selection on either side to detect an eviction without walking the index.
fn entries_outside_selection(index: &git2::Index, paths: &HashSet<&Path>) -> usize {
    let selected = paths
        .iter()
        .filter(|path| {
            index
                .get_path(path, 0)
                .is_some_and(|entry| entry.path.as_slice() == path.as_os_str().as_encoded_bytes())
        })
        .count();
    index.len() - selected
}

fn index_path_conflict() -> TrunkError {
    TrunkError::new(
        Code::IndexConflict,
        "Include both the file and its conflicting paths in the selection.",
    )
}

/// Whether staging should record the path rather than remove it. `Path::exists()`
/// follows symlinks, so a link whose target is gone reads as deleted and the whole
/// link is dropped from the index; `symlink_metadata` stats the link itself. Only a
/// path that is gone reads as absent: one that will not stat is still there.
fn present_in_workdir(abs_path: &Path) -> Result<bool, TrunkError> {
    match abs_path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(TrunkError::new(
            Code::IoError,
            format!("Cannot read {}: {error}", abs_path.display()),
        )),
    }
}

/// The index takes literal paths. A rename is displayed as the destination, so
/// selecting it also restores the source. Removing all selected entries before
/// restoring HEAD lets a file and a directory at the same path trade places.
fn restore_staged_paths(
    index: &mut git2::Index,
    diff: &git2::Diff<'_>,
    paths: &HashSet<&Path>,
) -> Result<(), TrunkError> {
    let mut restore = Vec::new();
    for delta in diff.deltas() {
        let destination = delta.new_file().path().filter(|path| paths.contains(path));
        if let Some(path) = destination {
            index.remove_path(path)?;
        }

        let head = delta.old_file();
        if let Some(path) = head
            .path()
            .filter(|path| head.exists() && (destination.is_some() || paths.contains(path)))
        {
            if destination != Some(path) {
                index.remove_path(path)?;
            }
            restore.push(index_entry(
                path.as_os_str().as_encoded_bytes(),
                head.id(),
                head.mode().into(),
            ));
        }
    }

    for entry in restore {
        let before = index.len();
        index.add(&entry)?;
        // libgit2 evicts a file's ancestors or descendants if they collide.
        // Every selected path was removed above, so an eviction here would
        // silently unstage a different row. Leave the on-disk index untouched.
        if index.len() != before + 1 {
            return Err(index_path_conflict());
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSelection<'a> {
    WholeHunk,
    /// Zero-based indices in the hunk, counting context and no-newline markers.
    Lines(&'a [u32]),
}

/// Stages the selection in the hunk `is_shown` picks out of the file's unstaged diff.
///
/// # Errors
///
/// Returns `stale_hunk` when the file's unstaged diff no longer holds the hunk the view
/// showed, `patch_parse_failed` when the rebuilt patch will not parse,
/// `line_apply_failed` when it will not apply, and the git error when the diff will not
/// read.
pub fn stage_lines(
    repo: &Repository,
    file_path: &[u8],
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    options: &DiffRequestOptions,
) -> Result<(), TrunkError> {
    let patch = unstaged_patch(repo, file_path, options)?;
    let selection = selected_patch(file_path, &patch, is_shown, selection, Direction::Apply)?;

    apply_to_index(repo, selection.as_ref())
}

/// Unstages the selection in the hunk `is_shown` picks out of the file's staged diff.
///
/// # Errors
///
/// As `stage_lines`, against the file's staged diff.
pub fn unstage_lines(
    repo: &Repository,
    file_path: &[u8],
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    options: &DiffRequestOptions,
) -> Result<(), TrunkError> {
    let patch = staged_patch(repo, file_path, options)?;
    let selection = selected_patch(file_path, &patch, is_shown, selection, Direction::Revert)?;

    apply_to_index(repo, selection.as_ref())
}

/// Discards the selection in the hunk `is_shown` picks out of the file's unstaged diff.
///
/// # Errors
///
/// As `stage_lines`.
pub fn discard_lines(
    repo: &Repository,
    file_path: &[u8],
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    options: &DiffRequestOptions,
) -> Result<(), TrunkError> {
    // A tracked deletion has no file here. The patch tells us whether
    // the original must exist or its path must still be vacant.
    let root = discard::working_tree(repo)
        .map_err(|error| TrunkError::new(Code::LineApplyFailed, error.to_string()))?;
    let original = discard::Entry::before_diff(repo, file_path);
    let patch = unstaged_patch(repo, file_path, options)?;
    let Some(change) = selected_patch(file_path, &patch, is_shown, selection, Direction::Revert)?
    else {
        return Ok(());
    };

    if change
        .deltas()
        .any(|delta| delta.status() == Delta::Deleted)
    {
        // libgit2 removes a deleted path without comparing the file it unlinks.
        return original?.discard(repo, patch);
    }

    discard::apply_selection(repo, &root, git_path(file_path)?, original, patch, &change)
}

/// The file's unstaged diff, index to working tree, as the view built it. A file with no
/// unstaged change, or a binary one, no longer holds the hunk the view showed.
fn unstaged_patch<'r>(
    repo: &'r Repository,
    file_path: &[u8],
    options: &DiffRequestOptions,
) -> Result<Patch<'r>, TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, options)?;
    let index = file_index(&diff, file_path).ok_or_else(|| stale_hunk(file_path))?;

    Patch::from_diff(&diff, index)?.ok_or_else(|| stale_hunk(file_path))
}

/// The file's staged diff, HEAD to index, as the view built it, found as the view finds
/// it.
fn staged_patch<'r>(
    repo: &'r Repository,
    file_path: &[u8],
    options: &DiffRequestOptions,
) -> Result<Patch<'r>, TrunkError> {
    let diff = staged_diff(repo, options)?;
    let index = file_index(&diff, file_path).ok_or_else(|| stale_hunk(file_path))?;

    Patch::from_diff(&diff, index)?.ok_or_else(|| stale_hunk(file_path))
}

fn selected_patch(
    file_path: &[u8],
    patch: &Patch<'_>,
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    direction: Direction,
) -> Result<Option<Diff<'static>>, TrunkError> {
    let (hunk_index, hunk) = hunks_of(patch)?
        .into_iter()
        .enumerate()
        .find(|(_, hunk)| is_shown(hunk))
        .ok_or_else(|| stale_hunk(file_path))?;
    let lines = match selection {
        LineSelection::WholeHunk => &hunk.changed_lines(),
        LineSelection::Lines(indices) => indices,
    };
    let includes_change = lines
        .iter()
        .filter_map(|&index| hunk.lines.get(index as usize))
        .any(|line| matches!(line.origin, Origin::Add | Origin::Delete));
    if !includes_change {
        return Ok(None);
    }

    let text = partial_patch_text(file_path, patch, hunk_index, lines, direction)?;
    Diff::from_buffer(&text)
        .map(Some)
        .map_err(|error| TrunkError::new(Code::PatchParseFailed, error.message().to_owned()))
}

/// The refusal of an action on a hunk the file no longer holds.
fn stale_hunk(file_path: &[u8]) -> TrunkError {
    TrunkError::new(
        Code::StaleHunk,
        format!(
            "{} changed since its diff was shown",
            display_git_path(file_path).0
        ),
    )
}

fn apply_to_index(repo: &Repository, selection: Option<&Diff<'_>>) -> Result<(), TrunkError> {
    let Some(patch) = selection else {
        return Ok(());
    };

    for delta in patch.deltas() {
        if matches!(delta.status(), Delta::Added | Delta::Renamed) {
            check_index_destination(&repo.index()?, &delta)?;
        }
    }

    apply(repo, patch, ApplyLocation::Index)
}

fn apply(repo: &Repository, patch: &Diff<'_>, location: ApplyLocation) -> Result<(), TrunkError> {
    repo.apply(patch, location, None)
        .map_err(|e| TrunkError::new(Code::LineApplyFailed, e.message().to_owned()))
}

/// libgit2 replaces a conflicting parent or subtree when it adds an index
/// entry. Only the source of this rename is allowed to disappear.
fn check_index_destination(index: &Index, delta: &git2::DiffDelta<'_>) -> Result<(), TrunkError> {
    let source = delta.old_file();
    let from = source.path().filter(|_| source.exists());
    let target = delta.new_file();
    let to = target.path().ok_or_else(index_path_conflict)?;
    for ancestor in to
        .ancestors()
        .take_while(|path| !path.as_os_str().is_empty())
    {
        if Some(ancestor) != from && index.get_path(ancestor, 0).is_some() {
            return Err(index_path_conflict());
        }
    }

    let mut prefix = to.as_os_str().as_encoded_bytes().to_vec();
    prefix.push(b'/');
    match index.find_prefix(prefix.as_slice()) {
        Ok(first) => {
            // At most one entry in this range can be the rename source.
            for position in first..=first + 1 {
                if let Some(entry) = index.get(position)
                    && entry.path.starts_with(&prefix)
                    && Some(git_path(&entry.path)?) != from
                {
                    return Err(index_path_conflict());
                }
            }
        }
        Err(error) if error.code() == git2::ErrorCode::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    Ok(())
}

#[cfg(test)]
mod tests;
