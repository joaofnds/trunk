//! Moves a file's changes between the working tree and the index, as the GUI's
//! `stage_files_inner` and `unstage_files_inner` move them.
//!
//! See `src-tauri/src/commands/staging.rs` in the trunk repository at 259699f.

use std::fmt;
use std::path::Path;

use git2::{Diff, ErrorCode, Index, Repository};
use trunk_git::repository::index_entry;

use crate::detail::{self, RepoPath};

/// A file's changes the reader asked to move between the working tree and the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Staging {
    Stage(RepoPath),
    Unstage(RepoPath),
}

impl Staging {
    /// Moves the changes in `repo`.
    ///
    /// # Errors
    ///
    /// Returns why the changes stayed where they were.
    pub fn run(&self, repo: &Repository) -> Result<(), Refusal> {
        match self {
            Self::Stage(path) => stage_file(repo, path),
            Self::Unstage(path) => unstage_file(repo, path),
        }
    }
}

/// What was asked, as "stage a.txt".
impl fmt::Display for Staging {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stage(path) => write!(formatter, "stage {path}"),
            Self::Unstage(path) => write!(formatter, "unstage {path}"),
        }
    }
}

/// Why a file's changes stayed where they were. The index is left as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The file has a conflict now, which resolving it settles and staging does not.
    Conflicted,
    /// The index holds another path where this one goes, a file where this is a directory
    /// or the reverse, and moving this one first would drop that one from the index.
    Collides,
    /// Git's own reason, such as another git holding `index.lock`.
    Git(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflicted => formatter.write_str("it has a conflict now"),
            Self::Collides => formatter
                .write_str("it collides with another path in the index, which has to move first"),
            Self::Git(reason) => formatter.write_str(reason),
        }
    }
}

impl From<git2::Error> for Refusal {
    fn from(error: git2::Error) -> Self {
        Self::Git(error.message().to_owned())
    }
}

/// Stages the working tree's file at `path`, or its deletion when the working tree has no
/// file there.
///
/// # Errors
///
/// Returns the refusal when the index will not take the file.
pub fn stage_file(repo: &Repository, path: &RepoPath) -> Result<(), Refusal> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| Refusal::Git("the repository has no working tree".to_owned()))?;

    change_index(repo, |index| {
        ensure_no_conflict(index, path.as_path())?;
        let others = entries_besides(index, path);

        record_from(workdir, index, path.as_path())?;
        if entries_besides(index, path) != others {
            return Err(Refusal::Collides);
        }

        Ok(())
    })
}

/// Unstages the file at `path`, putting HEAD's version of it back in the index, or
/// leaving it out on a branch with no commit yet.
///
/// # Errors
///
/// Returns the refusal when HEAD will not read or the index will not take the file.
pub fn unstage_file(repo: &Repository, path: &RepoPath) -> Result<(), Refusal> {
    let head = detail::head_tree(repo)?;

    change_index(repo, |index| {
        ensure_no_conflict(index, path.as_path())?;
        let Some(head) = head else {
            index.remove_path(path.as_path())?;
            return Ok(());
        };

        let staged = detail::paired(repo.diff_tree_to_index(Some(&head), Some(index), None)?)?;
        restore_from_head(index, &staged, path)
    })
}

/// Takes `path` out of `index` and puts back what HEAD holds for it in `staged`, the
/// diff from HEAD to the index: a renamed file's source too, as its row names only where
/// it went.
fn restore_from_head(index: &mut Index, staged: &Diff<'_>, path: &RepoPath) -> Result<(), Refusal> {
    let mut restore = Vec::new();
    for delta in staged.deltas() {
        let destination = delta
            .new_file()
            .path_bytes()
            .filter(|&new| new == path.as_bytes());
        if destination.is_some() {
            index.remove_path(path.as_path())?;
        }

        let head = delta.old_file();
        let source = head
            .path_bytes()
            .filter(|&old| head.exists() && (destination.is_some() || old == path.as_bytes()));
        if let Some(source) = source {
            restore.push(index_entry(source, head.id(), head.mode().into()));
        }
    }

    for entry in restore {
        let before = index.len();
        index.add(&entry)?;
        if index.len() != before + 1 {
            return Err(Refusal::Collides);
        }
    }

    Ok(())
}

/// Runs `change` on `repo`'s index as it is on disk now, so another git's change since
/// `repo` last read it is kept, and writes what it made. A change refused, or not
/// written, leaves the index as it was, in the repository's copy as on disk, since every
/// read through `repo` shares that copy.
fn change_index(
    repo: &Repository,
    change: impl FnOnce(&mut Index) -> Result<(), Refusal>,
) -> Result<(), Refusal> {
    let mut index = repo.index()?;
    index.read(true)?;

    let changed = change(&mut index).and_then(|()| Ok(index.write()?));
    if changed.is_err() {
        index.read(true)?;
    }

    changed
}

/// Refuses a file whose conflict appeared after its list was read, as staging it would
/// mark the conflict resolved.
fn ensure_no_conflict(index: &Index, path: &Path) -> Result<(), Refusal> {
    if (1..=3).any(|stage| index.get_path(path, stage).is_some()) {
        return Err(Refusal::Conflicted);
    }

    Ok(())
}

/// How many entries `index` holds besides `path`'s own. Moving one path can only drop
/// others, as libgit2 drops a file's ancestors or descendants that collide with it, so a
/// change in this count is an eviction.
fn entries_besides(index: &Index, path: &RepoPath) -> usize {
    let own = index
        .get_path(path.as_path(), 0)
        .is_some_and(|entry| entry.path == path.as_bytes());

    index.len() - usize::from(own)
}

/// Records in `index` what `workdir` holds at `path`: the file, or its deletion when
/// nothing is there or an ordinary directory is. libgit2 records a submodule found at a
/// directory.
fn record_from(workdir: &Path, index: &mut Index, path: &Path) -> Result<(), git2::Error> {
    if workdir.join(path).symlink_metadata().is_err() {
        return index.remove_path(path);
    }

    match index.add_path(path) {
        Err(error) if error.code() == ErrorCode::Directory => index.remove_path(path),
        added => added,
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use git2::Repository;

    use super::{Refusal, stage_file, unstage_file};
    use crate::detail::{ChangedFile, Status, Uncommitted, uncommitted};
    use crate::fixture::{commit_files, conflict, fixture, stage, stage_move};

    /// Puts a directory holding the file `nested` where the file `name` was.
    fn replace_with_a_directory(workdir: &Path, name: &str) {
        let item = workdir.join(name);
        fs::remove_file(&item).unwrap();
        fs::create_dir(&item).unwrap();
        fs::write(item.join("nested"), "new\n").unwrap();
    }

    fn file(path: &str, status: Status) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            old_path: None,
            status,
        }
    }

    #[test]
    fn staging_a_modified_file_moves_its_change_to_the_staged_side() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        fs::write(dir.path().join("a"), "2\n").unwrap();

        stage_file(&repo, &"a".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                staged: vec![file("a", Status::Modified)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn staging_a_file_gone_from_the_working_tree_stages_its_deletion() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        fs::remove_file(dir.path().join("a")).unwrap();

        stage_file(&repo, &"a".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                staged: vec![file("a", Status::Deleted)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn staging_a_link_whose_target_is_gone_stages_the_link() {
        let (dir, repo) = fixture();
        symlink("gone", dir.path().join("link")).unwrap();

        stage_file(&repo, &"link".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                staged: vec![file("link", Status::Added)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn staging_a_file_a_directory_replaced_stages_its_deletion() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))], "first");
        replace_with_a_directory(dir.path(), "item");

        stage_file(&repo, &"item".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("item/nested", Status::Added)],
                staged: vec![file("item", Status::Deleted)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn staging_a_file_git_cannot_read_refuses_and_stages_nothing() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        fs::write(dir.path().join("a"), "2\n").unwrap();
        fs::set_permissions(dir.path().join("a"), Permissions::from_mode(0o000)).unwrap();

        let staged = stage_file(&repo, &"a".into());

        fs::set_permissions(dir.path().join("a"), Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            (
                matches!(staged, Err(Refusal::Git(_))),
                uncommitted(&repo).unwrap().staged
            ),
            (true, Vec::new())
        );
    }

    macro_rules! refusal_cases {
        ($($name:ident: $refusal:expr => $reads:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!($refusal.to_string(), $reads);
            }
        )*};
    }

    refusal_cases! {
        a_conflict_reads_as_the_reason: Refusal::Conflicted => "it has a conflict now",
        a_collision_says_the_other_path_moves_first: Refusal::Collides
            => "it collides with another path in the index, which has to move first",
        git_s_reason_reads_as_git_gave_it: Refusal::Git("index is locked".to_owned())
            => "index is locked",
    }

    #[test]
    fn staging_refuses_a_file_with_a_conflict_and_leaves_the_conflict() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let staged = stage_file(&repo, &"a".into());

        assert_eq!(
            (staged, uncommitted(&repo).unwrap().conflicted),
            (
                Err(Refusal::Conflicted),
                vec![file("a", Status::Conflicted)]
            )
        );
    }

    #[test]
    fn staging_refuses_a_file_that_would_drop_another_path_from_the_index() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))], "first");
        replace_with_a_directory(dir.path(), "item");

        let staged = stage_file(&repo, &"item/nested".into());

        assert_eq!(
            (staged, uncommitted(&repo).unwrap().staged),
            (Err(Refusal::Collides), vec![])
        );
    }

    #[test]
    fn staging_keeps_what_another_git_staged_since_the_index_was_read() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n")), ("b", Some("1\n"))], "first");
        fs::write(dir.path().join("a"), "2\n").unwrap();
        uncommitted(&repo).unwrap();
        stage(&Repository::open(dir.path()).unwrap(), &[("b", "2\n")]);

        stage_file(&repo, &"a".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap().staged,
            [file("a", Status::Modified), file("b", Status::Modified)]
        );
    }

    #[test]
    fn unstaging_a_staged_change_moves_it_back_to_the_unstaged_side() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        stage(&repo, &[("a", "2\n")]);

        unstage_file(&repo, &"a".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("a", Status::Modified)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn unstaging_a_file_on_a_branch_with_no_commit_leaves_it_untracked() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("a", "1\n")]);

        unstage_file(&repo, &"a".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("a", Status::Added)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn unstaging_a_file_head_does_not_have_leaves_it_untracked() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        stage(&repo, &[("b", "1\n")]);

        unstage_file(&repo, &"b".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("b", Status::Added)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn unstaging_a_staged_rename_puts_back_the_file_it_came_from() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[("old", Some(&"the same lines\n".repeat(20)))],
            "first",
        );
        stage_move(&repo, "old", "new");

        unstage_file(&repo, &"new".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("new", Status::Added), file("old", Status::Deleted)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn unstaging_a_staged_deletion_puts_the_file_back_in_the_index() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        fs::remove_file(dir.path().join("a")).unwrap();
        stage_file(&repo, &"a".into()).unwrap();

        unstage_file(&repo, &"a".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("a", Status::Deleted)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn unstaging_a_name_that_reads_as_a_pattern_leaves_the_names_it_matches_staged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a*", Some("1\n")), ("ab", Some("1\n"))], "first");
        stage(&repo, &[("a*", "2\n"), ("ab", "2\n")]);

        unstage_file(&repo, &"a*".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap().staged,
            [file("ab", Status::Modified)]
        );
    }

    #[test]
    fn unstaging_refuses_a_file_that_would_drop_another_path_from_the_index() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))], "first");
        replace_with_a_directory(dir.path(), "item");
        stage_file(&repo, &"item".into()).unwrap();
        stage_file(&repo, &"item/nested".into()).unwrap();

        let unstaged = unstage_file(&repo, &"item".into());

        assert_eq!(
            (unstaged, uncommitted(&repo).unwrap().staged),
            (
                Err(Refusal::Collides),
                vec![
                    file("item", Status::Deleted),
                    file("item/nested", Status::Added)
                ]
            )
        );
    }

    #[test]
    fn unstaging_refuses_a_file_with_a_conflict_and_leaves_the_conflict() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let unstaged = unstage_file(&repo, &"a".into());

        assert_eq!(
            (unstaged, uncommitted(&repo).unwrap().conflicted),
            (
                Err(Refusal::Conflicted),
                vec![file("a", Status::Conflicted)]
            )
        );
    }
}
