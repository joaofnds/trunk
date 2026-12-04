//! Moves a file's changes between the working tree and the index, as the GUI's
//! `stage_files_inner` and `unstage_files_inner` move them.
//!
//! See `src-tauri/src/commands/staging.rs` in the trunk repository at 259699f.

use std::path::Path;
use std::{fmt, io};

use git2::{ApplyLocation, Diff, ErrorCode, Index, Repository};
use trunk_git::diff::{Hunk, Line, detect_renames, head_tree};
use trunk_git::error::TrunkError;
use trunk_git::repository::index_entry;

use crate::detail::{Changeset, RepoPath};
use crate::diff;
use crate::patch::{Direction, hunk_patch};

/// A file's changes the reader asked to move between the working tree and the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Staging {
    Stage(Part),
    Unstage(Part),
}

/// Which of a file's changes staging moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Every change to the file at the path.
    File(RepoPath),
    /// The hunk of the file's diff the reader was shown.
    Hunk(RepoPath, Hunk),
}

impl Staging {
    /// Moves the changes in `repo`.
    ///
    /// # Errors
    ///
    /// Returns why the changes stayed where they were.
    pub fn run(&self, repo: &Repository) -> Result<(), Refusal> {
        match self {
            Self::Stage(Part::File(path)) => stage_file(repo, path),
            Self::Stage(Part::Hunk(path, shown)) => stage_hunk(repo, path, shown),
            Self::Unstage(Part::File(path)) => unstage_file(repo, path),
            Self::Unstage(Part::Hunk(path, shown)) => unstage_hunk(repo, path, shown),
        }
    }
}

/// What was asked, as "stage a.txt" or "unstage a hunk of a.txt".
impl fmt::Display for Staging {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stage(part) => write!(formatter, "stage {part}"),
            Self::Unstage(part) => write!(formatter, "unstage {part}"),
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path) => write!(formatter, "{path}"),
            Self::Hunk(path, _) => write!(formatter, "a hunk of {path}"),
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
    /// The file no longer has the hunk its diff showed.
    Stale,
    /// The working tree would not show what it holds at the path, for the system's reason.
    Unreadable(String),
    /// The repository is bare, so it holds no file to stage.
    NoWorkingTree,
    /// Git's own reason, such as another git holding `index.lock`.
    Git(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflicted => formatter.write_str("it has a conflict now"),
            Self::Collides => formatter
                .write_str("it collides with another path in the index, which has to move first"),
            Self::Stale => formatter.write_str("the file changed since its diff was shown"),
            Self::Unreadable(reason) => {
                write!(
                    formatter,
                    "the working tree's file would not read: {reason}"
                )
            }
            Self::NoWorkingTree => formatter.write_str("the repository has no working tree"),
            Self::Git(reason) => formatter.write_str(reason),
        }
    }
}

impl From<git2::Error> for Refusal {
    fn from(error: git2::Error) -> Self {
        Self::Git(error.message().to_owned())
    }
}

impl From<TrunkError> for Refusal {
    fn from(error: TrunkError) -> Self {
        Self::Git(error.message)
    }
}

/// Stages the working tree's file at `path`, or its deletion when the working tree has no
/// file there.
///
/// # Errors
///
/// Returns the refusal when the index will not take the file.
pub fn stage_file(repo: &Repository, path: &RepoPath) -> Result<(), Refusal> {
    let workdir = repo.workdir().ok_or(Refusal::NoWorkingTree)?;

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
    let head = head_tree(repo)?;

    change_index(repo, |index| {
        ensure_no_conflict(index, path.as_path())?;
        let Some(head) = head else {
            index.remove_path(path.as_path())?;
            return Ok(());
        };

        let mut staged = repo.diff_tree_to_index(Some(&head), Some(index), None)?;
        detect_renames(&mut staged)?;
        restore_from_head(index, &staged, path)
    })
}

/// Stages the hunk `shown` of the unstaged diff of the file at `path`, and nothing else
/// of the file.
///
/// # Errors
///
/// Returns the refusal when the file no longer has that hunk or the index will not take
/// it.
pub fn stage_hunk(repo: &Repository, path: &RepoPath, shown: &Hunk) -> Result<(), Refusal> {
    let text = shown_hunk_patch(repo, &Changeset::Unstaged, path, shown, Direction::Apply)?;

    apply_to_index(repo, &text)
}

/// Unstages the hunk `shown` of the staged diff of the file at `path`, and nothing else
/// of the file.
///
/// # Errors
///
/// Returns the refusal when the file no longer has that hunk or the index will not take
/// it back.
pub fn unstage_hunk(repo: &Repository, path: &RepoPath, shown: &Hunk) -> Result<(), Refusal> {
    let text = shown_hunk_patch(repo, &Changeset::Staged, path, shown, Direction::Revert)?;

    apply_to_index(repo, &text)
}

/// The patch taking the hunk `shown` alone in `direction`, found in the diff `changeset`
/// shows the file at `path` in as it is now.
fn shown_hunk_patch(
    repo: &Repository,
    changeset: &Changeset,
    path: &RepoPath,
    shown: &Hunk,
    direction: Direction,
) -> Result<Vec<u8>, Refusal> {
    let diff = diff::diff_of(repo, changeset, path)?;
    let file_patch = diff::patch_of(&diff, path)?.ok_or(Refusal::Stale)?;
    let position = diff::file_diff(&file_patch)?
        .hunks
        .iter()
        .position(|hunk| is_shown_as(hunk, shown))
        .ok_or(Refusal::Stale)?;

    Ok(hunk_patch(path, &file_patch, position, direction)?)
}

/// Whether `hunk` is the hunk `shown` was, by the same lines starting on the same line of
/// the old side. The old side is the one an edit elsewhere leaves in place, as the working
/// tree changes under an unstaged diff and the index under a staged one.
fn is_shown_as(hunk: &Hunk, shown: &Hunk) -> bool {
    let same_line = |(line, shown): (&Line, &Line)| {
        line.origin == shown.origin && line.content == shown.content
    };

    hunk.old_start == shown.old_start
        && hunk.lines.len() == shown.lines.len()
        && hunk.lines.iter().zip(&shown.lines).all(same_line)
}

fn apply_to_index(repo: &Repository, patch: &[u8]) -> Result<(), Refusal> {
    repo.apply(&Diff::from_buffer(patch)?, ApplyLocation::Index, None)?;

    Ok(())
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
/// directory. A path the working tree will not show is refused rather than taken for
/// nothing, which would stage a file's deletion while it is there.
fn record_from(workdir: &Path, index: &mut Index, path: &Path) -> Result<(), Refusal> {
    if let Err(error) = workdir.join(path).symlink_metadata() {
        return match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Ok(index.remove_path(path)?),
            _ => Err(Refusal::Unreadable(error.to_string())),
        };
    }

    let recorded = match index.add_path(path) {
        Err(error) if error.code() == ErrorCode::Directory => index.remove_path(path),
        added => added,
    };

    Ok(recorded?)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use git2::Repository;
    use trunk_git::diff::Hunk;
    use trunk_git::repository::index_entry;

    use super::{Refusal, stage_file, stage_hunk, unstage_file, unstage_hunk};
    use crate::detail::{ChangedFile, Changeset, Status, Uncommitted, uncommitted};
    use crate::diff;
    use crate::fixture::{commit_files, conflict, fixture, stage, stage_move};

    /// Puts a directory holding the file `nested` where the file `name` was.
    fn replace_with_a_directory(workdir: &Path, name: &str) {
        let item = workdir.join(name);
        fs::remove_file(&item).unwrap();
        fs::create_dir(&item).unwrap();
        fs::write(item.join("nested"), "new\n").unwrap();
    }

    /// Thirty numbered lines, each one in `rewritten` reading "rewritten" after its number.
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

    /// The hunk at `position` in the diff `changeset` shows the file `path` in.
    fn shown_hunk(repo: &Repository, changeset: &Changeset, path: &str, position: usize) -> Hunk {
        diff::read(repo, changeset, &path.into())
            .unwrap()
            .hunks
            .swap_remove(position)
    }

    /// The paths the index on disk holds.
    fn index_paths(repo: &Repository) -> Vec<String> {
        let mut index = repo.index().unwrap();
        index.read(true).unwrap();

        index
            .iter()
            .map(|entry| String::from_utf8(entry.path).unwrap())
            .collect()
    }

    /// What the index on disk holds for the file `path`.
    fn staged_bytes(repo: &Repository, path: &str) -> Vec<u8> {
        let mut index = repo.index().unwrap();
        index.read(true).unwrap();
        let entry = index.get_path(Path::new(path), 0).unwrap();

        repo.find_blob(entry.id).unwrap().content().to_vec()
    }

    /// The mode the index on disk records for the file `path`, in octal.
    fn staged_mode(repo: &Repository, path: &str) -> String {
        let mut index = repo.index().unwrap();
        index.read(true).unwrap();

        format!("{:o}", index.get_path(Path::new(path), 0).unwrap().mode)
    }

    /// Writes `contents` to the file `name` with the owner's execute bit set.
    fn write_executable(workdir: &Path, name: &str, contents: &str) {
        fs::write(workdir.join(name), contents).unwrap();
        fs::set_permissions(workdir.join(name), Permissions::from_mode(0o755)).unwrap();
    }

    const EXECUTABLE: &str = "100755";

    fn staged_text(repo: &Repository, path: &str) -> String {
        String::from_utf8(staged_bytes(repo, path)).unwrap()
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
    fn staging_a_file_whose_directory_a_file_replaced_stages_its_deletion() {
        let (dir, repo) = fixture();
        fs::create_dir(dir.path().join("d")).unwrap();
        commit_files(&repo, &[("d/a", Some("1\n"))], "first");
        fs::remove_dir_all(dir.path().join("d")).unwrap();
        fs::write(dir.path().join("d"), "now a file\n").unwrap();

        stage_file(&repo, &"d/a".into()).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("d", Status::Added)],
                staged: vec![file("d/a", Status::Deleted)],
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

    #[test]
    fn staging_a_file_in_a_directory_that_will_not_open_refuses_and_stages_nothing() {
        let (dir, repo) = fixture();
        fs::create_dir(dir.path().join("d")).unwrap();
        commit_files(&repo, &[("d/a", Some("1\n"))], "first");
        fs::write(dir.path().join("d/a"), "2\n").unwrap();
        fs::set_permissions(dir.path().join("d"), Permissions::from_mode(0o600)).unwrap();

        let staged = stage_file(&repo, &"d/a".into());

        fs::set_permissions(dir.path().join("d"), Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            (
                matches!(staged, Err(Refusal::Unreadable(_))),
                uncommitted(&repo).unwrap().staged
            ),
            (true, Vec::new())
        );
    }

    #[test]
    fn staging_in_a_repository_with_no_working_tree_refuses_for_that_reason() {
        let dir = tempfile::TempDir::new().unwrap();
        let repo = Repository::init_bare(dir.path()).unwrap();

        let staged = stage_file(&repo, &"a".into());

        assert_eq!(staged, Err(Refusal::NoWorkingTree));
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

    #[test]
    fn staging_a_hunk_stages_its_lines_alone() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
        fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
        let first = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);

        stage_hunk(&repo, &"a".into(), &first).unwrap();

        assert_eq!(staged_text(&repo, "a"), numbered(&[2]));
    }

    #[test]
    fn staging_the_hunk_of_an_untracked_file_stages_the_file() {
        let (dir, repo) = fixture();
        fs::create_dir(dir.path().join("sub")).unwrap();
        fs::write(dir.path().join("sub/new"), "new content\n").unwrap();
        let only = shown_hunk(&repo, &Changeset::Unstaged, "sub/new", 0);

        stage_hunk(&repo, &"sub/new".into(), &only).unwrap();

        assert_eq!(staged_text(&repo, "sub/new"), "new content\n");
    }

    macro_rules! stale_hunk_cases {
        ($($name:ident: $since:expr,)*) => {$(
            #[test]
            fn $name() {
                let (dir, repo) = fixture();
                commit_files(&repo, &[("a", Some("hello\n"))], "first");
                fs::write(dir.path().join("a"), "changed\n").unwrap();
                let shown = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);
                fs::write(dir.path().join("a"), $since).unwrap();

                let refused = stage_hunk(&repo, &"a".into(), &shown);

                assert_eq!((refused, staged_text(&repo, "a")), (Err(Refusal::Stale), "hello\n".to_owned()));
            }
        )*};
    }

    stale_hunk_cases! {
        staging_a_hunk_whose_lines_changed_since_shown_refuses_it: b"changed again\n",
        staging_a_hunk_of_a_file_left_clean_since_shown_refuses_it: b"hello\n",
        staging_a_hunk_of_a_file_turned_binary_since_shown_refuses_it: b"changed\0binary\n",
        staging_a_hunk_that_grew_since_shown_refuses_it: b"changed\nmore\n",
    }

    /// A file of two blocks ten lines apart, each its middle line, `first` or `second`,
    /// between three lines of "same" on either side, so a change to both is two hunks of
    /// the same lines.
    fn two_alike_blocks(first: &str, second: &str) -> String {
        let block = |middle: &str| format!("same\nsame\nsame\n{middle}\nsame\nsame\nsame\n");

        [block(first), "apart\n".repeat(10), block(second)].concat()
    }

    #[test]
    fn staging_the_second_of_two_hunks_with_the_same_lines_stages_the_second() {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[("a", Some(&two_alike_blocks("old", "old")))],
            "first",
        );
        fs::write(dir.path().join("a"), two_alike_blocks("new", "new")).unwrap();
        let second = shown_hunk(&repo, &Changeset::Unstaged, "a", 1);

        stage_hunk(&repo, &"a".into(), &second).unwrap();

        assert_eq!(staged_text(&repo, "a"), two_alike_blocks("old", "new"));
    }

    #[test]
    fn staging_a_hunk_after_a_line_was_inserted_above_it_stages_that_hunk() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
        fs::write(dir.path().join("a"), numbered(&[10, 25])).unwrap();
        let second = shown_hunk(&repo, &Changeset::Unstaged, "a", 1);
        fs::write(
            dir.path().join("a"),
            format!("inserted\n{}", numbered(&[10, 25])),
        )
        .unwrap();

        stage_hunk(&repo, &"a".into(), &second).unwrap();

        assert_eq!(staged_text(&repo, "a"), numbered(&[25]));
    }

    #[test]
    fn staging_the_hunk_of_a_file_marked_intent_to_add_stages_the_file() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        fs::write(dir.path().join("new"), "one\ntwo\n").unwrap();
        mark_intent_to_add(&repo, "new");
        let only = shown_hunk(&repo, &Changeset::Unstaged, "new", 0);

        stage_hunk(&repo, &"new".into(), &only).unwrap();

        assert_eq!(staged_text(&repo, "new"), "one\ntwo\n");
    }

    #[test]
    fn unstaging_a_hunk_unstages_its_lines_alone() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
        fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
        stage_file(&repo, &"a".into()).unwrap();
        let first = shown_hunk(&repo, &Changeset::Staged, "a", 0);

        unstage_hunk(&repo, &"a".into(), &first).unwrap();

        assert_eq!(staged_text(&repo, "a"), numbered(&[29]));
    }

    #[test]
    fn unstaging_a_hunk_of_a_file_unstaged_since_shown_refuses_it() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("hello\n"))], "first");
        fs::write(dir.path().join("a"), "changed\n").unwrap();
        stage_file(&repo, &"a".into()).unwrap();
        let shown = shown_hunk(&repo, &Changeset::Staged, "a", 0);
        unstage_file(&repo, &"a".into()).unwrap();

        let refused = unstage_hunk(&repo, &"a".into(), &shown);

        assert_eq!(
            (refused, staged_text(&repo, "a")),
            (Err(Refusal::Stale), "hello\n".to_owned())
        );
    }

    #[test]
    fn unstaging_a_hunk_after_a_line_was_staged_above_it_unstages_that_hunk() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
        fs::write(dir.path().join("a"), numbered(&[10, 25])).unwrap();
        stage_file(&repo, &"a".into()).unwrap();
        let second = shown_hunk(&repo, &Changeset::Staged, "a", 1);
        fs::write(
            dir.path().join("a"),
            format!("inserted\n{}", numbered(&[10, 25])),
        )
        .unwrap();
        stage_file(&repo, &"a".into()).unwrap();

        unstage_hunk(&repo, &"a".into(), &second).unwrap();

        assert_eq!(
            staged_text(&repo, "a"),
            format!("inserted\n{}", numbered(&[10]))
        );
    }

    macro_rules! staged_rename_cases {
        ($($name:ident: $from:literal -> $to:literal beside $beside:expr, leaves $left:expr,)*) => {$(
            #[test]
            fn $name() {
                let (dir, repo) = fixture();
                let beside: &[&str] = &$beside;
                let committed: Vec<_> = beside.iter().map(|&name| (name, Some("beside\n"))).collect();
                commit_files(&repo, &[committed, vec![($from, Some(&numbered(&[])))]].concat(), "first");
                stage_move(&repo, $from, $to);
                stage(&repo, &[($to, &numbered(&[7]))]);
                let only = shown_hunk(&repo, &Changeset::Staged, $to, 0);

                unstage_hunk(&repo, &$to.into(), &only).unwrap();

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

    macro_rules! quoted_name_cases {
        ($($name:ident: $path:literal,)*) => {$(
            #[test]
            fn $name() {
                let (dir, repo) = fixture();
                commit_files(&repo, &[($path, Some("one\n"))], "first");
                fs::write(dir.path().join($path), "one\ntwo\n").unwrap();
                let only = shown_hunk(&repo, &Changeset::Unstaged, $path, 0);

                stage_hunk(&repo, &$path.into(), &only).unwrap();

                assert_eq!(staged_text(&repo, $path), "one\ntwo\n");
            }
        )*};
    }

    quoted_name_cases! {
        staging_the_hunk_of_a_file_whose_name_holds_a_backslash_and_a_space_stages_it: "back\\slash name",
        staging_the_hunk_of_a_file_whose_name_holds_quotes_stages_it: "say \"hi\"",
        staging_the_hunk_of_a_file_whose_name_holds_every_control_byte_stages_it:
            "c\x01\x02\x03\x04\x05\x06\x07\x08\t\n\x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\x7f",
    }

    #[test]
    fn staging_a_hunk_keeps_the_bytes_that_are_not_utf8() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\n"))], "first");
        fs::write(dir.path().join("a"), b"one\n\xff\xfe\n").unwrap();
        let only = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);

        stage_hunk(&repo, &"a".into(), &only).unwrap();

        assert_eq!(staged_bytes(&repo, "a"), b"one\n\xff\xfe\n");
    }

    #[test]
    fn staging_a_hunk_of_an_executable_keeps_it_executable() {
        let (dir, repo) = fixture();
        write_executable(dir.path(), "run", "one\n");
        commit_files(&repo, &[("run", Some("one\n"))], "first");
        fs::write(dir.path().join("run"), "one\ntwo\n").unwrap();
        let only = shown_hunk(&repo, &Changeset::Unstaged, "run", 0);

        stage_hunk(&repo, &"run".into(), &only).unwrap();

        assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
    }

    #[test]
    fn unstaging_a_hunk_of_an_executable_keeps_it_executable() {
        let (dir, repo) = fixture();
        write_executable(dir.path(), "run", "one\n");
        commit_files(&repo, &[("run", Some("one\n"))], "first");
        fs::write(dir.path().join("run"), "one\ntwo\n").unwrap();
        stage_file(&repo, &"run".into()).unwrap();
        let only = shown_hunk(&repo, &Changeset::Staged, "run", 0);

        unstage_hunk(&repo, &"run".into(), &only).unwrap();

        assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
    }

    #[test]
    fn staging_the_hunk_of_an_untracked_executable_stages_it_executable() {
        let (dir, repo) = fixture();
        write_executable(dir.path(), "run", "one\n");
        let only = shown_hunk(&repo, &Changeset::Unstaged, "run", 0);

        stage_hunk(&repo, &"run".into(), &only).unwrap();

        assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
    }

    #[test]
    fn staging_the_hunk_of_a_deleted_file_stages_its_deletion() {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[("a", Some("one\ntwo\n")), ("b", Some("1\n"))],
            "first",
        );
        fs::remove_file(dir.path().join("a")).unwrap();
        let only = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);

        stage_hunk(&repo, &"a".into(), &only).unwrap();

        assert_eq!(index_paths(&repo), ["b"]);
    }

    #[test]
    fn unstaging_the_hunk_of_a_staged_new_file_leaves_it_untracked() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        stage(&repo, &[("new", "one\ntwo\n")]);
        let only = shown_hunk(&repo, &Changeset::Staged, "new", 0);

        unstage_hunk(&repo, &"new".into(), &only).unwrap();

        assert_eq!(
            (index_paths(&repo), dir.path().join("new").exists()),
            (vec!["a".to_owned()], true)
        );
    }

    #[test]
    fn unstaging_the_hunk_of_a_staged_deletion_stages_the_file_again() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\ntwo\n"))], "first");
        fs::remove_file(dir.path().join("a")).unwrap();
        stage_file(&repo, &"a".into()).unwrap();
        let only = shown_hunk(&repo, &Changeset::Staged, "a", 0);

        unstage_hunk(&repo, &"a".into(), &only).unwrap();

        assert_eq!(staged_text(&repo, "a"), "one\ntwo\n");
    }

    #[test]
    fn staging_a_hunk_of_a_file_with_a_conflict_now_refuses_it_and_leaves_the_conflict() {
        let (other_dir, other) = fixture();
        commit_files(&other, &[("a", Some("base\n"))], "base");
        fs::write(other_dir.path().join("a"), "ours\n").unwrap();
        let shown = shown_hunk(&other, &Changeset::Unstaged, "a", 0);
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let staged = stage_hunk(&repo, &"a".into(), &shown);

        assert_eq!(
            (staged, uncommitted(&repo).unwrap().conflicted),
            (Err(Refusal::Stale), vec![file("a", Status::Conflicted)])
        );
    }

    #[test]
    fn staging_a_hunk_that_rewrites_an_unterminated_last_line_stages_it() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\ntwo"))], "first");
        fs::write(dir.path().join("a"), "one\nTWO").unwrap();
        let only = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);

        stage_hunk(&repo, &"a".into(), &only).unwrap();

        assert_eq!(staged_text(&repo, "a"), "one\nTWO");
    }

    #[test]
    fn unstaging_a_hunk_that_rewrites_an_unterminated_last_line_unstages_it() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\ntwo"))], "first");
        fs::write(dir.path().join("a"), "one\nTWO").unwrap();
        stage_file(&repo, &"a".into()).unwrap();
        let only = shown_hunk(&repo, &Changeset::Staged, "a", 0);

        unstage_hunk(&repo, &"a".into(), &only).unwrap();

        assert_eq!(staged_text(&repo, "a"), "one\ntwo");
    }
}
