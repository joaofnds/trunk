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
use crate::error::TrunkError;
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
        .ok_or_else(|| TrunkError::new("bare_repo", "Cannot stage in a bare repository"))?;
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
    let path = Path::new(
        std::str::from_utf8(bytes)
            .map_err(|_| TrunkError::new("invalid_path", "Invalid filename on this platform"))?,
    );
    if bytes.is_empty()
        || bytes.contains(&0)
        || !path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return Err(TrunkError::new(
            "invalid_path",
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
                "file_conflicted",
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
        "index_conflict",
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
            "io_error",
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
        .map_err(|error| TrunkError::new("line_apply_failed", error.to_string()))?;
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
        .map_err(|error| TrunkError::new("patch_parse_failed", error.message().to_owned()))
}

/// The refusal of an action on a hunk the file no longer holds.
fn stale_hunk(file_path: &[u8]) -> TrunkError {
    TrunkError::new(
        "stale_hunk",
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
        .map_err(|e| TrunkError::new("line_apply_failed", e.message().to_owned()))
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
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use git2::Repository;

    use super::{DiscardBatch, EmptyParent, stage_paths, unstage_paths};
    use crate::error::TrunkError;
    use crate::status::{Change, WorkingTree, working_tree};
    use crate::test_repo::{
        HeldMode, commit_files, conflict, file, fixture, replace_with_a_directory, stage,
        stage_move,
    };

    fn code(result: Result<(), TrunkError>) -> Result<(), String> {
        result.map_err(|error| error.code)
    }

    #[test]
    fn discarding_a_file_never_follows_a_parent_replaced_by_a_symlink() {
        let (dir, repo) = fixture();
        let outside = tempfile::tempdir().unwrap();
        let draft = outside.path().join("draft");
        fs::write(&draft, "keep").unwrap();
        symlink(outside.path(), dir.path().join("folder")).unwrap();

        let selected = std::path::Path::new("folder/draft");
        let mut batch = DiscardBatch::inspect(&repo, [selected]).unwrap();
        let result = batch.remove_untracked(selected, EmptyParent::Remove);

        assert!(result.is_err());
        assert_eq!(fs::read(draft).unwrap(), b"keep");
    }

    #[test]
    fn staging_a_modified_file_moves_its_change_to_the_staged_side() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        fs::write(dir.path().join("a"), "2\n").unwrap();

        stage_paths(&repo, &["a"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                staged: vec![file("a", Change::Modified)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn staging_several_files_stages_each_of_them() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n")), ("b", Some("1\n"))]);
        fs::write(dir.path().join("a"), "2\n").unwrap();
        fs::write(dir.path().join("b"), "2\n").unwrap();

        stage_paths(&repo, &["a", "b"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap().staged,
            [file("a", Change::Modified), file("b", Change::Modified)]
        );
    }

    #[test]
    fn staging_a_file_gone_from_the_working_tree_stages_its_deletion() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        fs::remove_file(dir.path().join("a")).unwrap();

        stage_paths(&repo, &["a"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                staged: vec![file("a", Change::Deleted)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn staging_a_link_whose_target_is_gone_stages_the_link() {
        let (dir, repo) = fixture();
        symlink("gone", dir.path().join("link")).unwrap();

        stage_paths(&repo, &["link"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                staged: vec![file("link", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn staging_a_file_whose_directory_a_file_replaced_stages_its_deletion() {
        let (dir, repo) = fixture();
        fs::create_dir(dir.path().join("d")).unwrap();
        commit_files(&repo, &[("d/a", Some("1\n"))]);
        fs::remove_dir_all(dir.path().join("d")).unwrap();
        fs::write(dir.path().join("d"), "now a file\n").unwrap();

        stage_paths(&repo, &["d/a"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                staged: vec![file("d/a", Change::Deleted)],
                unstaged: vec![file("d", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn staging_a_file_a_directory_replaced_stages_its_deletion() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))]);
        replace_with_a_directory(&repo, "item");

        stage_paths(&repo, &["item"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                staged: vec![file("item", Change::Deleted)],
                unstaged: vec![file("item/nested", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn staging_keeps_what_another_git_staged_since_the_index_was_read() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n")), ("b", Some("1\n"))]);
        fs::write(dir.path().join("a"), "2\n").unwrap();
        working_tree(&repo).unwrap();
        stage(&Repository::open(dir.path()).unwrap(), &[("b", "2\n")]);

        stage_paths(&repo, &["a"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap().staged,
            [file("a", Change::Modified), file("b", Change::Modified)]
        );
    }

    #[test]
    fn staging_a_file_git_cannot_read_refuses_and_stages_nothing() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        let unreadable = dir.path().join("a");
        fs::write(&unreadable, "2\n").unwrap();
        let held = HeldMode::new(&unreadable, 0o000, 0o644);

        let staged = code(stage_paths(&repo, &["a"]));

        drop(held);
        assert_eq!(
            (staged, working_tree(&repo).unwrap().staged),
            (Err("git_error".to_owned()), vec![])
        );
    }

    #[test]
    fn staging_a_file_in_a_directory_that_will_not_open_refuses_and_stages_nothing() {
        let (dir, repo) = fixture();
        fs::create_dir(dir.path().join("d")).unwrap();
        commit_files(&repo, &[("d/a", Some("1\n"))]);
        fs::write(dir.path().join("d/a"), "2\n").unwrap();
        let locked = dir.path().join("d");
        let held = HeldMode::new(&locked, 0o600, 0o755);

        let staged = code(stage_paths(&repo, &["d/a"]));

        drop(held);
        assert_eq!(
            (staged, working_tree(&repo).unwrap().staged),
            (Err("io_error".to_owned()), vec![])
        );
    }

    #[test]
    fn staging_in_a_repository_with_no_working_tree_refuses_for_that_reason() {
        let dir = tempfile::TempDir::new().unwrap();
        let repo = Repository::init_bare(dir.path()).unwrap();

        let staged = code(stage_paths(&repo, &["a"]));

        assert_eq!(staged, Err("bare_repo".to_owned()));
    }

    #[test]
    fn staging_refuses_a_path_that_names_no_repository_file() {
        let (_dir, repo) = fixture();

        let staged = code(stage_paths(&repo, &["../outside"]));

        assert_eq!(staged, Err("invalid_path".to_owned()));
    }

    #[test]
    fn staging_refuses_a_file_with_a_conflict_and_leaves_the_conflict() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let staged = code(stage_paths(&repo, &["a"]));

        assert_eq!(
            (staged, working_tree(&repo).unwrap().conflicted),
            (
                Err("file_conflicted".to_owned()),
                vec![file("a", Change::Conflicted)]
            )
        );
    }

    #[test]
    fn staging_refuses_a_file_that_would_drop_another_path_from_the_index() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))]);
        replace_with_a_directory(&repo, "item");

        let staged = code(stage_paths(&repo, &["item/nested"]));

        assert_eq!(
            (staged, working_tree(&repo).unwrap().staged),
            (Err("index_conflict".to_owned()), vec![])
        );
    }

    #[test]
    fn staging_a_file_with_the_paths_it_would_drop_stages_them_together() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))]);
        replace_with_a_directory(&repo, "item");

        stage_paths(&repo, &["item", "item/nested"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap().staged,
            [
                file("item", Change::Deleted),
                file("item/nested", Change::New)
            ]
        );
    }

    #[test]
    fn unstaging_a_staged_change_moves_it_back_to_the_unstaged_side() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        stage(&repo, &[("a", "2\n")]);

        unstage_paths(&repo, &["a"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("a", Change::Modified)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn unstaging_a_file_on_a_branch_with_no_commit_leaves_it_untracked() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("a", "1\n")]);

        unstage_paths(&repo, &["a"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("a", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn unstaging_a_file_head_does_not_have_leaves_it_untracked() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        stage(&repo, &[("b", "1\n")]);

        unstage_paths(&repo, &["b"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("b", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn unstaging_a_staged_rename_puts_back_the_file_it_came_from() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("old", Some(&"the same lines\n".repeat(20)))]);
        stage_move(&repo, "old", "new");

        unstage_paths(&repo, &["new"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("new", Change::New), file("old", Change::Deleted)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn unstaging_a_staged_deletion_puts_the_file_back_in_the_index() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        fs::remove_file(dir.path().join("a")).unwrap();
        stage_paths(&repo, &["a"]).unwrap();

        unstage_paths(&repo, &["a"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("a", Change::Deleted)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn unstaging_a_name_that_reads_as_a_pattern_leaves_the_names_it_matches_staged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a*", Some("1\n")), ("ab", Some("1\n"))]);
        stage(&repo, &[("a*", "2\n"), ("ab", "2\n")]);

        unstage_paths(&repo, &["a*"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap().staged,
            [file("ab", Change::Modified)]
        );
    }

    #[test]
    fn unstaging_refuses_a_file_that_would_drop_another_path_from_the_index() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))]);
        replace_with_a_directory(&repo, "item");
        stage_paths(&repo, &["item", "item/nested"]).unwrap();

        let unstaged = code(unstage_paths(&repo, &["item"]));

        assert_eq!(
            (unstaged, working_tree(&repo).unwrap().staged),
            (
                Err("index_conflict".to_owned()),
                vec![
                    file("item", Change::Deleted),
                    file("item/nested", Change::New)
                ]
            )
        );
    }

    #[test]
    fn unstaging_refuses_a_file_with_a_conflict_and_leaves_the_conflict() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let unstaged = code(unstage_paths(&repo, &["a"]));

        assert_eq!(
            (unstaged, working_tree(&repo).unwrap().conflicted),
            (
                Err("file_conflicted".to_owned()),
                vec![file("a", Change::Conflicted)]
            )
        );
    }

    mod lines {
        use std::fs::{self, Permissions};
        use std::os::unix::fs::PermissionsExt as _;
        use std::path::Path;

        use git2::{Patch, Repository};

        use super::code;
        use crate::diff::{
            DiffRequestOptions, Hunk, Origin, file_index, hunks_of, staged_diff, unstaged_view_diff,
        };
        use crate::repository::index_entry;
        use crate::staging::{
            LineSelection, discard_lines, stage_lines, stage_paths, unstage_lines, unstage_paths,
        };
        use crate::status::{Change, working_tree};
        use crate::test_repo::{
            commit_files, conflict, file, fixture, replace_with_a_directory, stage, stage_move,
        };

        /// Thirty numbered lines, each one in `rewritten` reading "rewritten" after its
        /// number.
        fn numbered(rewritten: &[u32]) -> String {
            (1..=30)
                .map(|number| {
                    if rewritten.contains(&number) {
                        format!("line {number} rewritten\n")
                    } else {
                        format!("line {number}\n")
                    }
                })
                .collect()
        }

        /// The hunk at `position` of the file's unstaged diff, as a view shows it.
        fn unstaged_hunk(repo: &Repository, path: &str, position: usize) -> Hunk {
            let diff = unstaged_view_diff(repo, path, &DiffRequestOptions::default()).unwrap();
            let file_patch = Patch::from_diff(&diff, 0).unwrap().unwrap();

            hunks_of(&file_patch).unwrap().swap_remove(position)
        }

        /// The hunk at `position` of the file's staged diff, as a view shows it.
        fn staged_hunk(repo: &Repository, path: &str, position: usize) -> Hunk {
            let diff = staged_diff(repo, &DiffRequestOptions::default()).unwrap();
            let index = file_index(&diff, path.as_bytes()).unwrap();
            let file_patch = Patch::from_diff(&diff, index).unwrap().unwrap();

            hunks_of(&file_patch).unwrap().swap_remove(position)
        }

        /// The index in `hunk` of its line of `origin` holding `content`.
        fn line_of(hunk: &Hunk, origin: Origin, content: &str) -> u32 {
            let position = hunk
                .lines
                .iter()
                .position(|line| line.origin == origin && line.content == content.as_bytes())
                .unwrap();

            u32::try_from(position).unwrap()
        }

        fn stage_shown_lines(repo: &Repository, shown: &Hunk, lines: &[u32]) {
            stage_lines(
                repo,
                b"a",
                |hunk| hunk.is_shown_as(shown),
                LineSelection::Lines(lines),
                &DiffRequestOptions::default(),
            )
            .unwrap();
        }

        fn stage_hunk(repo: &Repository, path: &str, shown: &Hunk) -> Result<(), String> {
            code(stage_lines(
                repo,
                path.as_bytes(),
                |hunk| hunk.is_shown_as(shown),
                LineSelection::WholeHunk,
                &DiffRequestOptions::default(),
            ))
        }

        fn unstage_hunk(repo: &Repository, path: &str, shown: &Hunk) -> Result<(), String> {
            code(unstage_lines(
                repo,
                path.as_bytes(),
                |hunk| hunk.is_shown_as(shown),
                LineSelection::WholeHunk,
                &DiffRequestOptions::default(),
            ))
        }

        fn discard_hunk(repo: &Repository, path: &str, shown: &Hunk) -> Result<(), String> {
            code(discard_lines(
                repo,
                path.as_bytes(),
                |hunk| hunk.is_shown_as(shown),
                LineSelection::WholeHunk,
                &DiffRequestOptions::default(),
            ))
        }

        /// What the index on disk holds for the file `path`.
        fn staged_bytes(repo: &Repository, path: &str) -> Vec<u8> {
            let mut index = repo.index().unwrap();
            index.read(true).unwrap();
            let entry = index.get_path(Path::new(path), 0).unwrap();

            repo.find_blob(entry.id).unwrap().content().to_vec()
        }

        fn staged_text(repo: &Repository, path: &str) -> String {
            String::from_utf8(staged_bytes(repo, path)).unwrap()
        }

        /// The mode the index on disk records for the file `path`, in octal.
        fn staged_mode(repo: &Repository, path: &str) -> String {
            let mut index = repo.index().unwrap();
            index.read(true).unwrap();

            format!("{:o}", index.get_path(Path::new(path), 0).unwrap().mode)
        }

        const EXECUTABLE: &str = "100755";

        /// The paths the index on disk holds.
        fn index_paths(repo: &Repository) -> Vec<String> {
            let mut index = repo.index().unwrap();
            index.read(true).unwrap();

            index
                .iter()
                .map(|entry| String::from_utf8(entry.path).unwrap())
                .collect()
        }

        /// Writes `contents` to the file `name` with the owner's execute bit set.
        fn write_executable(workdir: &Path, name: &str, contents: &str) {
            fs::write(workdir.join(name), contents).unwrap();
            fs::set_permissions(workdir.join(name), Permissions::from_mode(0o755)).unwrap();
        }

        /// Records `name` in the index as `git add --intent-to-add` does: an empty file
        /// marked as one whose content is still to come.
        fn mark_intent_to_add(repo: &Repository, name: &str) {
            let mut entry = index_entry(name.as_bytes(), repo.blob(b"").unwrap(), 0o100_644);
            entry.flags_extended |= INTENT_TO_ADD;
            let mut index = repo.index().unwrap();
            index.add(&entry).unwrap();
            index.write().unwrap();
        }

        /// `GIT_INDEX_ENTRY_INTENT_TO_ADD`, in libgit2's `index.h`.
        const INTENT_TO_ADD: u16 = 1 << 13;

        #[test]
        fn staging_a_hunk_stages_its_lines_alone() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some(&numbered(&[])))]);
            fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
            let first = unstaged_hunk(&repo, "a", 0);

            stage_hunk(&repo, "a", &first).unwrap();

            assert_eq!(staged_text(&repo, "a"), numbered(&[2]));
        }

        #[test]
        fn staging_one_line_of_a_hunk_stages_that_line_alone() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
            fs::write(dir.path().join("a"), "one\ntwo\nthree\nfour\n").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_lines(
                &repo,
                b"a",
                |hunk| hunk.is_shown_as(&only),
                LineSelection::Lines(&[2]),
                &DiffRequestOptions::default(),
            )
            .unwrap();

            assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
        }

        #[test]
        fn staging_a_hunk_shown_without_whitespace_changes_stages_its_lines_alone() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some(&numbered(&[])))]);
            let edited = numbered(&[21]).replace("line 2\n", "line 2   \n");
            fs::write(dir.path().join("a"), edited).unwrap();
            let ignoring = DiffRequestOptions {
                ignore_whitespace: true,
                ..DiffRequestOptions::default()
            };
            let diff = unstaged_view_diff(&repo, "a", &ignoring).unwrap();
            let shown = hunks_of(&Patch::from_diff(&diff, 0).unwrap().unwrap())
                .unwrap()
                .swap_remove(0);

            stage_lines(
                &repo,
                b"a",
                |hunk| hunk.is_shown_as(&shown),
                LineSelection::WholeHunk,
                &ignoring,
            )
            .unwrap();

            assert_eq!(staged_text(&repo, "a"), numbered(&[21]));
        }

        #[test]
        fn staging_the_hunk_of_an_untracked_file_stages_the_file() {
            let (dir, repo) = fixture();
            fs::create_dir(dir.path().join("sub")).unwrap();
            fs::write(dir.path().join("sub/new"), "new content\n").unwrap();
            let only = unstaged_hunk(&repo, "sub/new", 0);

            stage_hunk(&repo, "sub/new", &only).unwrap();

            assert_eq!(staged_text(&repo, "sub/new"), "new content\n");
        }

        macro_rules! stale_hunk_cases {
            ($($name:ident: $since:expr,)*) => {$(
                #[test]
                fn $name() {
                    let (dir, repo) = fixture();
                    commit_files(&repo, &[("a", Some("hello\n"))]);
                    fs::write(dir.path().join("a"), "changed\n").unwrap();
                    let shown = unstaged_hunk(&repo, "a", 0);
                    fs::write(dir.path().join("a"), $since).unwrap();

                    let refused = stage_hunk(&repo, "a", &shown);

                    assert_eq!(
                        (refused, staged_text(&repo, "a")),
                        (Err("stale_hunk".to_owned()), "hello\n".to_owned())
                    );
                }
            )*};
        }

        stale_hunk_cases! {
            staging_a_hunk_whose_lines_changed_since_shown_refuses_it: b"changed again\n",
            staging_a_hunk_of_a_file_left_clean_since_shown_refuses_it: b"hello\n",
            staging_a_hunk_of_a_file_turned_binary_since_shown_refuses_it: b"changed\0binary\n",
            staging_a_hunk_that_grew_since_shown_refuses_it: b"changed\nmore\n",
        }

        /// A file of two blocks ten lines apart, each its middle line, `first` or
        /// `second`, between three lines of "same" on either side, so a change to both is
        /// two hunks of the same lines.
        fn two_alike_blocks(first: &str, second: &str) -> String {
            let block = |middle: &str| format!("same\nsame\nsame\n{middle}\nsame\nsame\nsame\n");

            [block(first), "apart\n".repeat(10), block(second)].concat()
        }

        #[test]
        fn staging_the_second_of_two_hunks_with_the_same_lines_stages_the_second() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some(&two_alike_blocks("old", "old")))]);
            fs::write(dir.path().join("a"), two_alike_blocks("new", "new")).unwrap();
            let second = unstaged_hunk(&repo, "a", 1);

            stage_hunk(&repo, "a", &second).unwrap();

            assert_eq!(staged_text(&repo, "a"), two_alike_blocks("old", "new"));
        }

        #[test]
        fn staging_a_hunk_after_a_line_was_inserted_above_it_stages_that_hunk() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some(&numbered(&[])))]);
            fs::write(dir.path().join("a"), numbered(&[10, 25])).unwrap();
            let second = unstaged_hunk(&repo, "a", 1);
            let inserted = format!("inserted\n{}", numbered(&[10, 25]));
            fs::write(dir.path().join("a"), inserted).unwrap();

            stage_hunk(&repo, "a", &second).unwrap();

            assert_eq!(staged_text(&repo, "a"), numbered(&[25]));
        }

        #[test]
        fn staging_the_hunk_of_a_file_marked_intent_to_add_stages_the_file() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("1\n"))]);
            fs::write(dir.path().join("new"), "one\ntwo\n").unwrap();
            mark_intent_to_add(&repo, "new");
            let only = unstaged_hunk(&repo, "new", 0);

            stage_hunk(&repo, "new", &only).unwrap();

            assert_eq!(staged_text(&repo, "new"), "one\ntwo\n");
        }

        macro_rules! quoted_name_cases {
            ($($name:ident: $path:literal,)*) => {$(
                #[test]
                fn $name() {
                    let (dir, repo) = fixture();
                    commit_files(&repo, &[($path, Some("one\n"))]);
                    fs::write(dir.path().join($path), "one\ntwo\n").unwrap();
                    let only = unstaged_hunk(&repo, $path, 0);

                    stage_hunk(&repo, $path, &only).unwrap();

                    assert_eq!(staged_text(&repo, $path), "one\ntwo\n");
                }
            )*};
        }

        quoted_name_cases! {
            staging_the_hunk_of_a_file_whose_name_holds_a_backslash_and_a_space_stages_it:
                "back\\slash name",
            staging_the_hunk_of_a_file_whose_name_holds_quotes_stages_it: "say \"hi\"",
            staging_the_hunk_of_a_file_whose_name_holds_every_control_byte_stages_it:
                "c\x01\x02\x03\x04\x05\x06\x07\x08\t\n\x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\x7f",
        }

        #[test]
        fn staging_a_hunk_keeps_the_bytes_that_are_not_utf8() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\n"))]);
            fs::write(dir.path().join("a"), b"one\n\xff\xfe\n").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_hunk(&repo, "a", &only).unwrap();

            assert_eq!(staged_bytes(&repo, "a"), b"one\n\xff\xfe\n");
        }

        #[test]
        fn staging_a_hunk_of_an_executable_keeps_it_executable() {
            let (dir, repo) = fixture();
            write_executable(dir.path(), "run", "one\n");
            commit_files(&repo, &[("run", Some("one\n"))]);
            fs::write(dir.path().join("run"), "one\ntwo\n").unwrap();
            let only = unstaged_hunk(&repo, "run", 0);

            stage_hunk(&repo, "run", &only).unwrap();

            assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
        }

        #[test]
        fn staging_the_hunk_of_an_untracked_executable_stages_it_executable() {
            let (dir, repo) = fixture();
            write_executable(dir.path(), "run", "one\n");
            let only = unstaged_hunk(&repo, "run", 0);

            stage_hunk(&repo, "run", &only).unwrap();

            assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
        }

        #[test]
        fn staging_the_hunk_of_a_deleted_file_stages_its_deletion() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo\n")), ("b", Some("1\n"))]);
            fs::remove_file(dir.path().join("a")).unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_hunk(&repo, "a", &only).unwrap();

            assert_eq!(index_paths(&repo), ["b"]);
        }

        #[test]
        fn staging_a_hunk_that_rewrites_an_unterminated_last_line_stages_it() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo"))]);
            fs::write(dir.path().join("a"), "one\nTWO").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_hunk(&repo, "a", &only).unwrap();

            assert_eq!(staged_text(&repo, "a"), "one\nTWO");
        }

        #[test]
        fn staging_an_added_line_of_a_run_keeps_the_old_line_left_unstaged_above_it() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("a\n"))]);
            fs::write(dir.path().join("a"), "A\nB\n").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_shown_lines(&repo, &only, &[line_of(&only, Origin::Add, "B\n")]);

            assert_eq!(staged_text(&repo, "a"), "a\nB\n");
        }

        #[test]
        fn staging_a_line_added_after_an_unterminated_last_line_terminates_that_line() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo"))]);
            fs::write(dir.path().join("a"), "one\ntwo\nthree\n").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_shown_lines(&repo, &only, &[line_of(&only, Origin::Add, "three\n")]);

            assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
        }

        #[test]
        fn staging_a_line_added_after_an_unterminated_last_line_and_that_line_terminated_stages_each_once()
         {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo"))]);
            fs::write(dir.path().join("a"), "one\ntwo\nthree\n").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);
            let terminated = line_of(&only, Origin::Add, "two\n");
            let added = line_of(&only, Origin::Add, "three\n");

            stage_shown_lines(&repo, &only, &[terminated, added]);

            assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
        }

        #[test]
        fn staging_a_line_added_to_a_lone_unterminated_line_terminates_it() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("only"))]);
            fs::write(dir.path().join("a"), "only\nmore\n").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_shown_lines(&repo, &only, &[line_of(&only, Origin::Add, "more\n")]);

            assert_eq!(staged_text(&repo, "a"), "only\nmore\n");
        }

        #[test]
        fn staging_a_change_above_an_unterminated_last_line_leaves_that_line_unterminated() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("x\none\ntwo"))]);
            fs::write(dir.path().join("a"), "X\none\ntwo\nthree\n").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);
            let rewrite = [
                line_of(&only, Origin::Delete, "x\n"),
                line_of(&only, Origin::Add, "X\n"),
            ];

            stage_shown_lines(&repo, &only, &rewrite);

            assert_eq!(staged_text(&repo, "a"), "X\none\ntwo");
        }

        #[test]
        fn staging_the_hunk_of_a_file_emptied_stages_it_empty() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\n"))]);
            fs::write(dir.path().join("a"), "").unwrap();
            let only = unstaged_hunk(&repo, "a", 0);

            stage_hunk(&repo, "a", &only).unwrap();

            assert_eq!(staged_text(&repo, "a"), "");
        }

        #[test]
        fn staging_a_hunk_of_a_file_with_a_conflict_now_refuses_it_and_leaves_the_conflict() {
            let (other_dir, other) = fixture();
            commit_files(&other, &[("a", Some("base\n"))]);
            fs::write(other_dir.path().join("a"), "ours\n").unwrap();
            let shown = unstaged_hunk(&other, "a", 0);
            let (_dir, repo) = fixture();
            conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

            let staged = stage_hunk(&repo, "a", &shown);

            assert_eq!(
                (staged, working_tree(&repo).unwrap().conflicted),
                (
                    Err("stale_hunk".to_owned()),
                    vec![file("a", Change::Conflicted)]
                )
            );
        }

        #[test]
        fn unstaging_a_hunk_unstages_its_lines_alone() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some(&numbered(&[])))]);
            fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
            stage_paths(&repo, &["a"]).unwrap();
            let first = staged_hunk(&repo, "a", 0);

            unstage_hunk(&repo, "a", &first).unwrap();

            assert_eq!(staged_text(&repo, "a"), numbered(&[29]));
        }

        #[test]
        fn unstaging_one_line_of_a_hunk_unstages_that_line_alone() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
            fs::write(dir.path().join("a"), "one\ntwo\nthree\nfour\n").unwrap();
            stage_paths(&repo, &["a"]).unwrap();
            let only = staged_hunk(&repo, "a", 0);

            unstage_lines(
                &repo,
                b"a",
                |hunk| hunk.is_shown_as(&only),
                LineSelection::Lines(&[3]),
                &DiffRequestOptions::default(),
            )
            .unwrap();

            assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
        }

        #[test]
        fn unstaging_a_line_added_after_an_unterminated_last_line_keeps_that_line_terminated() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo"))]);
            fs::write(dir.path().join("a"), "one\ntwo\nthree\n").unwrap();
            stage_paths(&repo, &["a"]).unwrap();
            let only = staged_hunk(&repo, "a", 0);

            unstage_lines(
                &repo,
                b"a",
                |hunk| hunk.is_shown_as(&only),
                LineSelection::Lines(&[line_of(&only, Origin::Add, "three\n")]),
                &DiffRequestOptions::default(),
            )
            .unwrap();

            assert_eq!(staged_text(&repo, "a"), "one\ntwo\n");
        }

        #[test]
        fn unstaging_a_hunk_of_a_file_unstaged_since_shown_refuses_it() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("hello\n"))]);
            fs::write(dir.path().join("a"), "changed\n").unwrap();
            stage_paths(&repo, &["a"]).unwrap();
            let shown = staged_hunk(&repo, "a", 0);
            unstage_paths(&repo, &["a"]).unwrap();

            let refused = unstage_hunk(&repo, "a", &shown);

            assert_eq!(
                (refused, staged_text(&repo, "a")),
                (Err("stale_hunk".to_owned()), "hello\n".to_owned())
            );
        }

        #[test]
        fn unstaging_a_hunk_after_a_line_was_staged_above_it_unstages_that_hunk() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some(&numbered(&[])))]);
            fs::write(dir.path().join("a"), numbered(&[10, 25])).unwrap();
            stage_paths(&repo, &["a"]).unwrap();
            let second = staged_hunk(&repo, "a", 1);
            let inserted = format!("inserted\n{}", numbered(&[10, 25]));
            fs::write(dir.path().join("a"), &inserted).unwrap();
            stage_paths(&repo, &["a"]).unwrap();

            unstage_hunk(&repo, "a", &second).unwrap();

            assert_eq!(
                staged_text(&repo, "a"),
                format!("inserted\n{}", numbered(&[10]))
            );
        }

        #[test]
        fn a_regular_file_replaced_by_a_link_with_the_same_text_is_stale() {
            let (dir, repo) = fixture();
            let item = dir.path().join("item");
            fs::write(&item, "target").unwrap();
            let shown = unstaged_hunk(&repo, "item", 0);
            fs::remove_file(&item).unwrap();
            std::os::unix::fs::symlink("target", &item).unwrap();

            let refused = stage_hunk(&repo, "item", &shown);

            assert_eq!(refused, Err("stale_hunk".to_owned()));
            assert_eq!(index_paths(&repo), Vec::<String>::new());
        }

        #[test]
        fn an_edit_shown_before_a_rename_cannot_unstage_the_move() {
            let (_dir, repo) = fixture();
            commit_files(&repo, &[("util", Some(&numbered(&[])))]);
            stage(&repo, &[("util", &numbered(&[7]))]);
            let shown = staged_hunk(&repo, "util", 0);
            stage_move(&repo, "util", "math-util");

            let refused = unstage_hunk(&repo, "util", &shown);

            assert_eq!(refused, Err("stale_hunk".to_owned()));
            assert_eq!(index_paths(&repo), ["math-util"]);
            assert_eq!(staged_text(&repo, "math-util"), numbered(&[7]));
        }

        #[test]
        fn discarding_an_untracked_file_cannot_delete_a_new_child_with_the_same_contents() {
            let (dir, repo) = fixture();
            fs::write(dir.path().join("item"), "new\n").unwrap();
            let shown = unstaged_hunk(&repo, "item", 0);
            replace_with_a_directory(&repo, "item");

            let refused = discard_hunk(&repo, "item", &shown);

            assert_eq!(refused, Err("stale_hunk".to_owned()));
            assert_eq!(fs::read(dir.path().join("item/nested")).unwrap(), b"new\n");
        }

        #[test]
        fn reversing_a_rename_cannot_unstage_an_unrelated_child() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("item", Some(&numbered(&[])))]);
            stage_move(&repo, "item", "moved");
            stage(&repo, &[("moved", &numbered(&[7]))]);
            fs::create_dir(dir.path().join("item")).unwrap();
            stage(&repo, &[("item/nested", "keep me\n")]);
            let shown = staged_hunk(&repo, "moved", 0);

            let refused = unstage_hunk(&repo, "moved", &shown);

            assert_eq!(refused, Err("index_conflict".to_owned()));
            assert_eq!(index_paths(&repo), ["item/nested", "moved"]);
        }

        macro_rules! empty_selection_cases {
            ($($name:ident: $indices:expr,)*) => {$(
                #[test]
                fn $name() {
                    let (_dir, repo) = fixture();
                    commit_files(&repo, &[("util", Some(&numbered(&[])))]);
                    stage_move(&repo, "util", "math-util");
                    stage(&repo, &[("math-util", &numbered(&[7]))]);
                    let shown = staged_hunk(&repo, "math-util", 0);

                    unstage_lines(
                        &repo,
                        b"math-util",
                        |hunk| hunk.is_shown_as(&shown),
                        LineSelection::Lines(&$indices),
                        &DiffRequestOptions::default(),
                    )
                    .unwrap();

                    assert_eq!(index_paths(&repo), ["math-util"]);
                    assert_eq!(staged_text(&repo, "math-util"), numbered(&[7]));
                }
            )*};
        }

        empty_selection_cases! {
            unstaging_no_lines_leaves_a_rename_staged: [],
            unstaging_only_context_leaves_a_rename_staged: [0],
            unstaging_a_missing_line_leaves_a_rename_staged: [u32::MAX],
        }

        macro_rules! staged_rename_cases {
            ($($name:ident: $from:literal -> $to:literal beside $beside:expr, leaves $left:expr,)*) => {$(
                #[test]
                fn $name() {
                    let (dir, repo) = fixture();
                    let beside: &[&str] = &$beside;
                    let mut committed: Vec<_> =
                        beside.iter().map(|&name| (name, Some("beside\n"))).collect();
                    let original = numbered(&[]);
                    committed.push(($from, Some(&original)));
                    commit_files(&repo, &committed);
                    stage_move(&repo, $from, $to);
                    stage(&repo, &[($to, &numbered(&[7]))]);
                    let only = staged_hunk(&repo, $to, 0);

                    unstage_hunk(&repo, $to, &only).unwrap();

                    let left = $left.map(String::from).to_vec();
                    assert_eq!((index_paths(&repo), dir.path().join($to).exists()), (left, true));
                }
            )*};
        }

        staged_rename_cases! {
            unstaging_the_hunk_of_a_staged_rename_puts_back_the_file_it_came_from:
                "util" -> "math-util" beside [], leaves ["util"],
            unstaging_the_hunk_of_a_rename_between_paths_with_spaces_puts_back_the_old_path:
                "util file" -> "math util" beside [], leaves ["util file"],
            unstaging_the_hunk_of_a_rename_to_a_quoted_name_leaves_the_other_files_staged:
                "util" -> "\"x\"" beside ["x"], leaves ["util", "x"],
        }

        #[test]
        fn unstaging_a_hunk_of_an_executable_keeps_it_executable() {
            let (dir, repo) = fixture();
            write_executable(dir.path(), "run", "one\n");
            commit_files(&repo, &[("run", Some("one\n"))]);
            fs::write(dir.path().join("run"), "one\ntwo\n").unwrap();
            stage_paths(&repo, &["run"]).unwrap();
            let only = staged_hunk(&repo, "run", 0);

            unstage_hunk(&repo, "run", &only).unwrap();

            assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
        }

        #[test]
        fn unstaging_the_hunk_of_a_staged_new_file_leaves_it_untracked() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("1\n"))]);
            stage(&repo, &[("new", "one\ntwo\n")]);
            let only = staged_hunk(&repo, "new", 0);

            unstage_hunk(&repo, "new", &only).unwrap();

            assert_eq!(
                (index_paths(&repo), dir.path().join("new").exists()),
                (vec!["a".to_owned()], true)
            );
        }

        #[test]
        fn unstaging_the_hunk_of_a_staged_deletion_stages_the_file_again() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
            fs::remove_file(dir.path().join("a")).unwrap();
            stage_paths(&repo, &["a"]).unwrap();
            let only = staged_hunk(&repo, "a", 0);

            unstage_hunk(&repo, "a", &only).unwrap();

            assert_eq!(staged_text(&repo, "a"), "one\ntwo\n");
        }

        #[test]
        fn unstaging_a_hunk_that_rewrites_an_unterminated_last_line_unstages_it() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("one\ntwo"))]);
            fs::write(dir.path().join("a"), "one\nTWO").unwrap();
            stage_paths(&repo, &["a"]).unwrap();
            let only = staged_hunk(&repo, "a", 0);

            unstage_hunk(&repo, "a", &only).unwrap();

            assert_eq!(staged_text(&repo, "a"), "one\ntwo");
        }

        #[test]
        fn discarding_a_hunk_takes_its_lines_alone_out_of_the_working_tree() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some(&numbered(&[])))]);
            fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
            let first = unstaged_hunk(&repo, "a", 0);

            discard_hunk(&repo, "a", &first).unwrap();

            assert_eq!(
                (
                    fs::read_to_string(dir.path().join("a")).unwrap(),
                    staged_text(&repo, "a")
                ),
                (numbered(&[29]), numbered(&[]))
            );
        }

        #[test]
        fn discarding_an_untracked_executable_removes_only_that_file() {
            let (dir, repo) = fixture();
            write_executable(dir.path(), "tool", "#!/bin/sh\n");
            let shown = unstaged_hunk(&repo, "tool", 0);

            discard_hunk(&repo, "tool", &shown).unwrap();

            assert!(!dir.path().join("tool").exists());
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }

        #[test]
        fn discarding_an_untracked_link_leaves_its_target_alone() {
            let (dir, repo) = fixture();
            let link = dir.path().join("link");
            let target = dir.path().join("target");
            fs::write(&target, "keep\n").unwrap();
            std::os::unix::fs::symlink("target", &link).unwrap();
            let shown = unstaged_hunk(&repo, "link", 0);

            discard_hunk(&repo, "link", &shown).unwrap();

            assert!(!link.is_symlink());
            assert_eq!(fs::read(target).unwrap(), b"keep\n");
        }

        #[test]
        fn discarding_one_line_keeps_a_replacement_with_the_same_contents() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("notes", Some("base\n"))]);
            let path = dir.path().join("notes");
            let replacement = dir.path().join("saved");
            let draft = "base\nfirst\nsecond\n";
            fs::write(&path, draft).unwrap();
            fs::write(&replacement, draft).unwrap();
            let shown = unstaged_hunk(&repo, "notes", 0);

            let result = discard_lines(
                &repo,
                b"notes",
                |hunk| {
                    fs::rename(&replacement, &path).unwrap();
                    hunk.is_shown_as(&shown)
                },
                LineSelection::Lines(&[1]),
                &DiffRequestOptions::default(),
            );

            assert_eq!(fs::read_to_string(path).unwrap(), draft);
            assert_eq!(code(result), Err("stale_hunk".to_owned()));
        }

        #[test]
        fn discarding_a_hunk_keeps_private_access_and_the_working_executable_bit() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("script", Some("run\n"))]);
            repo.config()
                .unwrap()
                .set_bool("core.filemode", false)
                .unwrap();
            let script = dir.path().join("script");
            fs::write(&script, "run\necho draft\n").unwrap();
            fs::set_permissions(&script, Permissions::from_mode(0o700)).unwrap();
            let shown = unstaged_hunk(&repo, "script", 0);

            discard_hunk(&repo, "script", &shown).unwrap();

            assert_eq!(fs::read(&script).unwrap(), b"run\n");
            assert_eq!(
                fs::metadata(script).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }

        #[test]
        fn restoring_a_deleted_hunk_uses_the_working_tree_that_showed_it() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("notes", Some("staged\n"))]);
            fs::remove_file(dir.path().join("notes")).unwrap();
            let active = tempfile::tempdir().unwrap();
            repo.set_workdir(active.path(), false).unwrap();
            let shown = unstaged_hunk(&repo, "notes", 0);

            discard_hunk(&repo, "notes", &shown).unwrap();

            assert!(!dir.path().join("notes").exists());
            assert_eq!(fs::read(active.path().join("notes")).unwrap(), b"staged\n");
        }

        #[test]
        fn discarding_one_line_keeps_filters_and_leaves_no_draft_in_git() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[(".gitattributes", Some("*.txt text eol=crlf\n"))]);
            let path = dir.path().join("draft.txt");
            fs::write(&path, "private\r\nkeep\r\n").unwrap();
            let shown = unstaged_hunk(&repo, "draft.txt", 0);

            discard_lines(
                &repo,
                b"draft.txt",
                |hunk| hunk.is_shown_as(&shown),
                LineSelection::Lines(&[0]),
                &DiffRequestOptions::default(),
            )
            .unwrap();

            assert_eq!(fs::read(path).unwrap(), b"keep\r\n");
            let disk = Repository::open(dir.path()).unwrap();
            let stored = |bytes| {
                disk.odb()
                    .unwrap()
                    .exists(git2::Oid::hash_object(git2::ObjectType::Blob, bytes).unwrap())
            };
            assert!(!stored(b"private\nkeep\n"));
            assert!(!stored(b"keep\n"));
            assert_eq!(index_paths(&disk), [".gitattributes"]);
        }

        #[test]
        fn discarding_part_of_an_untracked_file_keeps_the_other_lines() {
            let (dir, repo) = fixture();
            let path = dir.path().join("notes");
            fs::write(&path, "first\nsecond\n").unwrap();
            let shown = unstaged_hunk(&repo, "notes", 0);

            discard_lines(
                &repo,
                b"notes",
                |hunk| hunk.is_shown_as(&shown),
                LineSelection::Lines(&[0]),
                &DiffRequestOptions::default(),
            )
            .unwrap();

            assert_eq!(fs::read(path).unwrap(), b"second\n");
        }

        #[test]
        fn discarding_an_untracked_file_uses_gits_cleaned_content() {
            let (dir, repo) = fixture();
            fs::write(dir.path().join(".gitattributes"), "*.txt text\n").unwrap();
            let path = dir.path().join("notes.txt");
            fs::write(&path, "shown\r\n").unwrap();
            let shown = unstaged_hunk(&repo, "notes.txt", 0);
            assert_eq!(shown.lines[0].content, b"shown\n");

            discard_hunk(&repo, "notes.txt", &shown).unwrap();

            assert!(!path.exists());
        }

        #[test]
        fn discarding_an_untracked_file_keeps_a_replacement_saved_after_the_hunk_matched() {
            let (dir, repo) = fixture();
            let path = dir.path().join("notes");
            let replacement = dir.path().join("saved");
            fs::write(&path, "shown\n").unwrap();
            fs::write(&replacement, "editor save\n").unwrap();
            let shown = unstaged_hunk(&repo, "notes", 0);

            let result = discard_lines(
                &repo,
                b"notes",
                |hunk| {
                    let matches = hunk.is_shown_as(&shown);
                    fs::rename(&replacement, &path).unwrap();
                    matches
                },
                LineSelection::WholeHunk,
                &DiffRequestOptions::default(),
            );

            assert_eq!(
                (code(result), fs::read_to_string(path).ok()),
                (
                    Err("stale_hunk".to_owned()),
                    Some("editor save\n".to_owned())
                )
            );
        }

        #[test]
        fn a_replacement_with_identical_text_is_still_a_different_file() {
            let (dir, repo) = fixture();
            let path = dir.path().join("notes");
            let replacement = dir.path().join("saved");
            fs::write(&path, "shown\n").unwrap();
            fs::write(&replacement, "shown\n").unwrap();
            let shown = unstaged_hunk(&repo, "notes", 0);

            let result = discard_lines(
                &repo,
                b"notes",
                |hunk| {
                    fs::rename(&replacement, &path).unwrap();
                    hunk.is_shown_as(&shown)
                },
                LineSelection::WholeHunk,
                &DiffRequestOptions::default(),
            );

            assert_eq!(code(result), Err("stale_hunk".to_owned()));
            assert_eq!(fs::read(path).unwrap(), b"shown\n");
        }

        #[test]
        fn retrying_an_interrupted_discard_points_to_the_recovered_file_and_keeps_both() {
            let (dir, repo) = fixture();
            let path = dir.path().join("notes");
            fs::write(&path, "new\n").unwrap();
            let shown = unstaged_hunk(&repo, "notes", 0);
            let key = git2::Oid::hash_object(git2::ObjectType::Blob, b"notes").unwrap();
            let recovery = format!(".trunk-discard-{key}");
            fs::create_dir(dir.path().join(&recovery)).unwrap();
            let saved = format!("{recovery}/original");
            fs::write(dir.path().join(&saved), "previous\n").unwrap();

            let error = discard_lines(
                &repo,
                b"notes",
                |hunk| hunk.is_shown_as(&shown),
                LineSelection::WholeHunk,
                &DiffRequestOptions::default(),
            )
            .unwrap_err();

            assert_eq!(error.code, "line_apply_failed");
            assert!(error.message.contains(&saved));
            assert_eq!(fs::read(path).unwrap(), b"new\n");
            assert_eq!(fs::read(dir.path().join(saved)).unwrap(), b"previous\n");
        }

        #[test]
        fn discarding_an_untracked_file_does_not_follow_a_renamed_parent() {
            let (dir, repo) = fixture();
            let parent = dir.path().join("drafts");
            let moved = dir.path().join("saved");
            fs::create_dir(&parent).unwrap();
            fs::write(parent.join("notes"), "shown\n").unwrap();
            let shown = unstaged_hunk(&repo, "drafts/notes", 0);

            let result = discard_lines(
                &repo,
                b"drafts/notes",
                |hunk| {
                    let matches = hunk.is_shown_as(&shown);
                    fs::rename(&parent, &moved).unwrap();
                    matches
                },
                LineSelection::WholeHunk,
                &DiffRequestOptions::default(),
            );

            assert_eq!(code(result), Err("stale_hunk".to_owned()));
            assert_eq!(fs::read(moved.join("notes")).unwrap(), b"shown\n");
        }

        #[test]
        fn discarding_a_hunk_of_a_file_changed_since_shown_refuses_it_and_leaves_the_file() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("hello\n"))]);
            fs::write(dir.path().join("a"), "changed\n").unwrap();
            let shown = unstaged_hunk(&repo, "a", 0);
            fs::write(dir.path().join("a"), "changed again\n").unwrap();

            let refused = discard_hunk(&repo, "a", &shown);

            assert_eq!(
                (refused, fs::read_to_string(dir.path().join("a")).unwrap()),
                (Err("stale_hunk".to_owned()), "changed again\n".to_owned())
            );
        }
    }
}
