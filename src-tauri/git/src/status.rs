use git2::{Delta, DiffDelta, Repository, Status, StatusOptions, StatusShow};

use crate::diff::{DiffRequestOptions, staged_diff};
use crate::error::TrunkError;

/// The one definition of "dirty" in Trunk, shared by the graph walk and the dirty
/// counters so the two cannot drift.
///
/// `include_ignored(false)` keeps ignored trees out of the scan, which libgit2's
/// defaults would otherwise walk on every refresh.
#[must_use]
pub fn dirty_status_options() -> StatusOptions {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .include_ignored(false)
        .recurse_untracked_dirs(true);
    opts
}

pub const STAGED_BITS: Status = Status::INDEX_NEW
    .union(Status::INDEX_MODIFIED)
    .union(Status::INDEX_DELETED)
    .union(Status::INDEX_RENAMED)
    .union(Status::INDEX_TYPECHANGE);

pub const UNSTAGED_BITS: Status = Status::WT_NEW
    .union(Status::WT_MODIFIED)
    .union(Status::WT_DELETED)
    .union(Status::WT_RENAMED)
    .union(Status::WT_TYPECHANGE);

pub const DIRTY_BITS: Status = STAGED_BITS.union(UNSTAGED_BITS).union(Status::CONFLICTED);

#[must_use]
pub fn worktree_dirty(repo: &Repository) -> bool {
    let mut opts = dirty_status_options();
    // Bare repos error here rather than reporting clean, and have no worktree to be dirty.
    repo.statuses(Some(&mut opts))
        .is_ok_and(|statuses| statuses.iter().any(|e| e.status().intersects(DIRTY_BITS)))
}

/// What became of a file between one side of the repository and the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    New,
    Modified,
    Deleted,
    Renamed,
    Typechange,
    Conflicted,
}

/// A file the working tree or the index holds changed, by the path git holds it under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: Vec<u8>,
    /// Where a renamed file came from.
    pub old_path: Option<Vec<u8>>,
    pub change: Change,
}

/// Every changed file, on the side it changed on: the index against HEAD is staged, the
/// working tree against the index is unstaged, and a conflicted file is on neither.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkingTree {
    pub staged: Vec<ChangedFile>,
    pub unstaged: Vec<ChangedFile>,
    pub conflicted: Vec<ChangedFile>,
}

/// The working tree's changed files, each staged rename paired into one.
///
/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn working_tree(repo: &Repository) -> Result<WorkingTree, TrunkError> {
    let staged_diff = staged_diff(repo, &DiffRequestOptions::default())?;
    let mut staged: Vec<_> = staged_diff
        .deltas()
        .filter_map(|delta| changed_file(&delta))
        .filter(|file| file.change != Change::Conflicted)
        .collect();
    staged.sort_by(|a, b| a.path.cmp(&b.path));

    let statuses = repo.statuses(Some(dirty_status_options().show(StatusShow::Workdir)))?;
    let (conflicted, unstaged) = statuses
        .iter()
        .filter_map(|entry| changed_file(&entry.index_to_workdir()?))
        .partition(|file| file.change == Change::Conflicted);

    Ok(WorkingTree {
        staged,
        unstaged,
        conflicted,
    })
}

/// The file `delta` names, which for a rename is the path it moved to, or `None` where the
/// file is as it was or cannot be read.
fn changed_file(delta: &DiffDelta<'_>) -> Option<ChangedFile> {
    let change = match delta.status() {
        Delta::Added | Delta::Untracked | Delta::Copied => Change::New,
        Delta::Modified => Change::Modified,
        Delta::Deleted => Change::Deleted,
        Delta::Renamed => Change::Renamed,
        Delta::Typechange => Change::Typechange,
        Delta::Conflicted => Change::Conflicted,
        Delta::Unmodified | Delta::Ignored | Delta::Unreadable => return None,
    };
    let old = delta.old_file().path_bytes();
    let path = delta.new_file().path_bytes().or(old)?;

    Some(ChangedFile {
        path: path.to_vec(),
        old_path: old.filter(|old| *old != path).map(<[u8]>::to_vec),
        change,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Change, ChangedFile, WorkingTree, working_tree};
    use crate::test_repo::{commit_files, conflict, file, fixture, stage, stage_move};

    fn renamed(from: &str, to: &str) -> ChangedFile {
        ChangedFile {
            old_path: Some(from.as_bytes().to_vec()),
            ..file(to, Change::Renamed)
        }
    }

    #[test]
    fn lists_each_file_on_the_side_it_changed_on() {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[
                ("both", Some("1\n")),
                ("edited", Some("1\n")),
                ("gone", Some("1\n")),
                ("staged", Some("1\n")),
            ],
        );
        stage(&repo, &[("both", "2\n"), ("staged", "2\n")]);
        fs::write(dir.path().join("both"), "3\n").unwrap();
        fs::write(dir.path().join("edited"), "2\n").unwrap();
        fs::remove_file(dir.path().join("gone")).unwrap();
        fs::write(dir.path().join("untracked"), "u\n").unwrap();

        let tree = working_tree(&repo).unwrap();

        assert_eq!(
            tree,
            WorkingTree {
                staged: vec![
                    file("both", Change::Modified),
                    file("staged", Change::Modified),
                ],
                unstaged: vec![
                    file("both", Change::Modified),
                    file("edited", Change::Modified),
                    file("gone", Change::Deleted),
                    file("untracked", Change::New),
                ],
                conflicted: Vec::new(),
            }
        );
    }

    #[test]
    fn a_file_replaced_by_a_link_is_unstaged_as_a_typechange() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        fs::remove_file(dir.path().join("a")).unwrap();
        std::os::unix::fs::symlink("elsewhere", dir.path().join("a")).unwrap();

        let tree = working_tree(&repo).unwrap();

        assert_eq!(tree.unstaged, [file("a", Change::Typechange)]);
    }

    #[test]
    fn a_file_staged_on_a_branch_with_no_commit_is_staged_as_new() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("first", "1\n")]);

        let tree = working_tree(&repo).unwrap();

        assert_eq!(tree.staged, [file("first", Change::New)]);
    }

    #[test]
    fn a_staged_rename_is_staged_once_naming_both_paths() {
        let (_dir, repo) = fixture();
        let contents = "the same lines\n".repeat(20);
        commit_files(&repo, &[("old", Some(&contents))]);
        stage_move(&repo, "old", "new");

        let tree = working_tree(&repo).unwrap();

        assert_eq!(tree.staged, [renamed("old", "new")]);
    }

    #[test]
    fn every_staged_rename_is_paired_past_gits_limit_on_comparisons() {
        let (_dir, repo) = fixture();
        repo.config()
            .unwrap()
            .set_i32("diff.renameLimit", 1)
            .unwrap();
        let names = ["a", "b", "c", "d"];
        let contents = names.map(|name| format!("the lines of {name}\n").repeat(20));
        for (name, contents) in names.iter().zip(&contents) {
            commit_files(&repo, &[(name, Some(contents))]);
        }
        for name in names {
            stage_move(&repo, name, &format!("moved-{name}"));
        }

        let tree = working_tree(&repo).unwrap();

        assert_eq!(
            tree.staged,
            names.map(|name| renamed(name, &format!("moved-{name}")))
        );
    }

    #[test]
    fn a_staged_rename_that_also_edits_the_file_is_staged_as_renamed() {
        let (_dir, repo) = fixture();
        let contents = "the same lines\n".repeat(20);
        commit_files(&repo, &[("old", Some(&contents))]);
        stage_move(&repo, "old", "new");
        stage(&repo, &[("new", &format!("{contents}one more\n"))]);

        let tree = working_tree(&repo).unwrap();

        assert_eq!(tree.staged, [renamed("old", "new")]);
    }

    #[test]
    fn a_conflicted_file_is_listed_only_among_the_conflicts() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let tree = working_tree(&repo).unwrap();

        assert_eq!(
            tree,
            WorkingTree {
                conflicted: vec![file("a", Change::Conflicted)],
                ..WorkingTree::default()
            }
        );
    }
}
