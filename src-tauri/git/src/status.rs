use git2::{DiffDelta, Repository, Status, StatusEntry, StatusOptions};

use crate::error::TrunkError;
use crate::line_origin::UncommittedChange;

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

/// Which staging views list a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Listing {
    pub staged: bool,
    pub unstaged: bool,
}

impl Listing {
    /// Whether the staging views leave out `change` to the file, as they leave out an
    /// edit to a skip-worktree file and the text of a file git ignores. A stash or a
    /// review keeps its change out of the staging views by design, so neither counts.
    #[must_use]
    pub const fn leaves_out(self, change: UncommittedChange) -> bool {
        match change {
            UncommittedChange::Staged => !self.staged,
            UncommittedChange::Unstaged | UncommittedChange::Untracked => !self.unstaged,
            UncommittedChange::Stashed | UncommittedChange::KeptByReview => false,
        }
    }
}

/// Which staging views list the file at `path`.
///
/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn listing(repo: &Repository, path: &[u8]) -> Result<Listing, TrunkError> {
    let mut opts = dirty_status_options();
    opts.pathspec(path.to_vec()).disable_pathspec_match(true);
    let statuses = repo.statuses(Some(&mut opts))?;

    let mut listed = Listing::default();
    for entry in statuses.iter() {
        listed.staged |= entry.status().intersects(STAGED_BITS);
        listed.unstaged |= entry.status().intersects(UNSTAGED_BITS);
    }
    Ok(listed)
}

/// Every changed file, on the side it changed on: the index against HEAD is staged, the
/// working tree against the index is unstaged, and a conflicted file is on neither.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkingTree {
    pub staged: Vec<ChangedFile>,
    pub unstaged: Vec<ChangedFile>,
    pub conflicted: Vec<ChangedFile>,
}

/// Dirty entries with each staged rename paired into one, as git status pairs them.
#[must_use]
pub fn working_tree_status_options() -> StatusOptions {
    let mut opts = dirty_status_options();
    opts.renames_head_to_index(true);
    opts
}

/// The working tree's changed files, each staged rename paired into one.
///
/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn working_tree(repo: &Repository) -> Result<WorkingTree, TrunkError> {
    let statuses = repo.statuses(Some(&mut working_tree_status_options()))?;

    let mut tree = WorkingTree::default();
    for entry in statuses.iter() {
        let status = entry.status();
        if status.contains(Status::CONFLICTED) {
            tree.conflicted.push(ChangedFile {
                path: entry.path_bytes().to_vec(),
                old_path: None,
                change: Change::Conflicted,
            });
            continue;
        }
        if let Some(change) = staged_change(status) {
            tree.staged
                .push(changed_file(&entry, entry.head_to_index(), change));
        }
        if let Some(change) = unstaged_change(status) {
            tree.unstaged
                .push(changed_file(&entry, entry.index_to_workdir(), change));
        }
    }

    Ok(tree)
}

/// libgit2 marks a rename that also changed the file both renamed and modified, and git
/// names it by its rename.
const fn staged_change(status: Status) -> Option<Change> {
    if status.contains(Status::INDEX_NEW) {
        return Some(Change::New);
    }
    if status.contains(Status::INDEX_RENAMED) {
        return Some(Change::Renamed);
    }
    if status.contains(Status::INDEX_MODIFIED) {
        return Some(Change::Modified);
    }
    if status.contains(Status::INDEX_DELETED) {
        return Some(Change::Deleted);
    }
    if status.contains(Status::INDEX_TYPECHANGE) {
        return Some(Change::Typechange);
    }
    None
}

const fn unstaged_change(status: Status) -> Option<Change> {
    if status.contains(Status::WT_NEW) {
        return Some(Change::New);
    }
    if status.contains(Status::WT_MODIFIED) {
        return Some(Change::Modified);
    }
    if status.contains(Status::WT_DELETED) {
        return Some(Change::Deleted);
    }
    if status.contains(Status::WT_RENAMED) {
        return Some(Change::Renamed);
    }
    if status.contains(Status::WT_TYPECHANGE) {
        return Some(Change::Typechange);
    }
    None
}

/// The file `delta` names on its side, which for a rename is the path it moved to.
fn changed_file(
    entry: &StatusEntry<'_>,
    delta: Option<DiffDelta<'_>>,
    change: Change,
) -> ChangedFile {
    let path = delta
        .as_ref()
        .and_then(|delta| delta.new_file().path_bytes())
        .unwrap_or_else(|| entry.path_bytes());
    let old_path = delta
        .as_ref()
        .and_then(|delta| delta.old_file().path_bytes())
        .filter(|old| *old != path);

    ChangedFile {
        path: path.to_vec(),
        old_path: old_path.map(<[u8]>::to_vec),
        change,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Change, ChangedFile, Listing, WorkingTree, listing, working_tree};
    use crate::test_repo::{
        commit_files, conflict, file, fixture, skip_worktree, stage, stage_move,
    };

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

    #[test]
    fn lists_a_file_on_each_side_it_changed_on() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("both", Some("1\n"))]);
        stage(&repo, &[("both", "2\n")]);
        fs::write(dir.path().join("both"), "3\n").unwrap();

        let both = listing(&repo, b"both").unwrap();

        assert_eq!(
            both,
            Listing {
                staged: true,
                unstaged: true
            }
        );
    }

    #[test]
    fn lists_a_file_git_does_not_track_as_unstaged() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("kept", Some("1\n"))]);
        fs::write(dir.path().join("new"), "1\n").unwrap();

        let new = listing(&repo, b"new").unwrap();

        assert_eq!(
            new,
            Listing {
                staged: false,
                unstaged: true
            }
        );
    }

    #[test]
    fn lists_no_edit_to_a_skip_worktree_file() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\n"))]);
        skip_worktree(&repo, "f");
        fs::write(dir.path().join("f"), "a\nb\n").unwrap();

        let f = listing(&repo, b"f").unwrap();

        assert_eq!(f, Listing::default());
    }

    #[test]
    fn lists_no_file_git_ignores() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[(".gitignore", Some(".env\n"))]);
        fs::write(dir.path().join(".env"), "SECRET=1\n").unwrap();

        let env = listing(&repo, b".env").unwrap();

        assert_eq!(env, Listing::default());
    }

    #[test]
    fn lists_a_conflicted_file_on_neither_side() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let a = listing(&repo, b"a").unwrap();

        assert_eq!(a, Listing::default());
    }

    #[test]
    fn lists_only_the_file_asked_for() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a*", Some("1\n")), ("ab", Some("1\n"))]);
        fs::write(dir.path().join("ab"), "2\n").unwrap();

        let pattern = listing(&repo, b"a*").unwrap();

        assert_eq!(pattern, Listing::default());
    }
}
