//! Moving a file's changes between the working tree and the index.

use std::collections::HashSet;
use std::hash::BuildHasher;
use std::path::Path;

use git2::{Index, Repository};

use crate::diff::{detect_renames, head_tree};
use crate::error::TrunkError;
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
        let mut staged = repo.diff_tree_to_index(Some(head), Some(index), None)?;
        detect_renames(&mut staged)?;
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use git2::Repository;

    use super::{stage_paths, unstage_paths};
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
}
