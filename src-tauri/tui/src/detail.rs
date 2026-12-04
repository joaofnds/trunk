//! What the detail pane shows for the selected row.
//!
//! It reads them as the GUI does (`get_commit_detail_inner`, `commit_diff` and `file_metadata_list` in
//! `src-tauri/src/commands/diff.rs`, and `src/lib/file-status.ts`, in the trunk repository
//! at 259699f).

use std::ffi::OsStr;
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use git2::{Delta, Diff, DiffDelta, DiffFindOptions, DiffOptions, Oid, Repository, Tree};
use trunk_git::status::dirty_status_options;

/// The graph row the pane describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Wip,
    /// A commit, by its full hash.
    Commit(String),
}

/// What the pane shows for a [`Selection`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    Uncommitted(Uncommitted),
    Commit(Commit, Changes),
}

impl Detail {
    /// Every file the pane lists, in the order it lists them, each with the changes its
    /// diff shows.
    #[must_use]
    pub fn files(&self) -> Vec<Listed<'_>> {
        match self {
            Self::Commit(commit, changes) => changes
                .files
                .iter()
                .map(|file| Listed {
                    changeset: Changeset::Commit(commit.oid.clone()),
                    file,
                })
                .collect(),
            Self::Uncommitted(uncommitted) => uncommitted
                .groups()
                .into_iter()
                .flat_map(|(group, files)| {
                    files.iter().map(move |file| Listed {
                        changeset: group.changeset(),
                        file,
                    })
                })
                .collect(),
        }
    }
}

/// Which changes a file's diff shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changeset {
    /// A commit's, against its first parent, by the commit's full hash.
    Commit(String),
    /// A conflicted file's, as the working tree holds it against HEAD, its conflict
    /// markers among them.
    Conflicted,
    /// The working tree's that the index does not hold.
    Unstaged,
    /// The index's that HEAD does not hold.
    Staged,
}

/// A file a detail lists, and the changes its diff shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<'d> {
    pub changeset: Changeset,
    pub file: &'d ChangedFile,
}

/// The working tree's changes, each on the side it is on, as the GUI's staging panel
/// lists them. A file changed on both sides is on both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uncommitted {
    /// Files the index holds a conflict for, which are on neither side until resolved.
    pub conflicted: Vec<ChangedFile>,
    /// Changes the working tree holds that the index does not, untracked files among
    /// them.
    pub unstaged: Vec<ChangedFile>,
    /// Changes the index holds that HEAD does not.
    pub staged: Vec<ChangedFile>,
}

impl Uncommitted {
    /// Each group of files, in the order the pane lists them: a conflict first, then
    /// what is unstaged, then what is staged, as the GUI's staging panel orders them.
    #[must_use]
    pub fn groups(&self) -> [(Group, &[ChangedFile]); 3] {
        [
            (Group::Conflicted, &self.conflicted),
            (Group::Unstaged, &self.unstaged),
            (Group::Staged, &self.staged),
        ]
    }
}

/// Which of the uncommitted changes' lists a file is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Conflicted,
    Unstaged,
    Staged,
}

impl Group {
    /// The changes a diff of a file in this group shows.
    #[must_use]
    pub const fn changeset(self) -> Changeset {
        match self {
            Self::Conflicted => Changeset::Conflicted,
            Self::Unstaged => Changeset::Unstaged,
            Self::Staged => Changeset::Staged,
        }
    }
}

/// The detail of `selection`.
///
/// # Errors
///
/// Returns the git error when the hash does not parse or [`commit`] or [`uncommitted`]
/// fails.
pub fn read(repo: &Repository, selection: &Selection) -> Result<Detail, git2::Error> {
    match selection {
        Selection::Wip => uncommitted(repo).map(Detail::Uncommitted),
        Selection::Commit(oid) => {
            let (commit, changes) = commit(repo, Oid::from_str(oid)?)?;
            Ok(Detail::Commit(commit, changes))
        }
    }
}

/// A commit's message, author and parents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub oid: String,
    pub summary: String,
    pub body: Option<String>,
    pub author_name: String,
    pub author_email: String,
    /// Seconds since the epoch.
    pub author_time: i64,
    /// The author's offset from UTC when they wrote it.
    pub author_offset_minutes: i32,
    pub parents: Vec<String>,
}

/// The files a change touched and the lines it added and removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub files: Vec<ChangedFile>,
    pub insertions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: RepoPath,
    /// Where a renamed file's content came from.
    pub old_path: Option<RepoPath>,
    pub status: Status,
}

/// A path from the repository's root as git holds it, bytes that need not be UTF-8, so
/// git and the file system find the file a lossy name would miss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPath(Vec<u8>);

impl RepoPath {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
    pub fn as_path(&self) -> &Path {
        Path::new(OsStr::from_bytes(&self.0))
    }
}

impl From<&[u8]> for RepoPath {
    fn from(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }
}

impl From<&str> for RepoPath {
    fn from(path: &str) -> Self {
        path.as_bytes().into()
    }
}

/// The path to read, with each byte sequence that is not UTF-8 drawn as U+FFFD.
impl fmt::Display for RepoPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&String::from_utf8_lossy(&self.0))
    }
}

/// A file's change in the GUI's file lists, which fold git's other kinds into these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Added,
    Modified,
    Deleted,
    Renamed,
    Typechange,
    Conflicted,
}

/// The commit `oid` and its changes against its first parent, or against nothing for a
/// root commit.
///
/// # Errors
///
/// Returns the git error when the commit, its trees or its diff will not read.
pub fn commit(repo: &Repository, oid: Oid) -> Result<(Commit, Changes), git2::Error> {
    let commit = repo.find_commit(oid)?;
    let diff = commit_diff(repo, &commit)?;

    let author = commit.author();
    let detail = Commit {
        oid: oid.to_string(),
        summary: commit
            .summary()
            .ok()
            .flatten()
            .unwrap_or_default()
            .to_owned(),
        body: commit
            .body()
            .ok()
            .flatten()
            .map(|body| body.trim_end().to_owned()),
        author_name: author.name().unwrap_or_default().to_owned(),
        author_email: author.email().unwrap_or_default().to_owned(),
        author_time: author.when().seconds(),
        author_offset_minutes: author.when().offset_minutes(),
        parents: commit
            .parent_ids()
            .map(|parent| parent.to_string())
            .collect(),
    };

    Ok((detail, changes(&diff)?))
}

/// The working tree's changes, read as the GUI's `get_status_inner` reads them: a staged
/// rename paired, an unstaged one not, as git pairs them.
///
/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn uncommitted(repo: &Repository) -> Result<Uncommitted, git2::Error> {
    let mut options = dirty_status_options();
    options.renames_head_to_index(true);
    let statuses = repo.statuses(Some(&mut options))?;

    let mut uncommitted = Uncommitted::default();
    for entry in statuses.iter() {
        if entry.status().is_conflicted() {
            uncommitted.conflicted.push(ChangedFile {
                path: entry.path_bytes().into(),
                old_path: None,
                status: Status::Conflicted,
            });
            continue;
        }
        if let Some(delta) = entry.head_to_index() {
            uncommitted.staged.push(changed_file(&delta));
        }
        if let Some(delta) = entry.index_to_workdir() {
            uncommitted.unstaged.push(changed_file(&delta));
        }
    }

    Ok(uncommitted)
}

pub(crate) fn commit_diff<'r>(
    repo: &'r Repository,
    commit: &git2::Commit<'r>,
) -> Result<Diff<'r>, git2::Error> {
    let tree = commit.tree()?;
    let parent_tree = if commit.parent_count() == 0 {
        None
    } else {
        Some(commit.parent(0)?.tree()?)
    };
    let diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), Some(&mut options()))?;

    paired(diff)
}

/// HEAD's tree, or none on a branch with no commit yet.
pub(crate) fn head_tree(repo: &Repository) -> Result<Option<Tree<'_>>, git2::Error> {
    match repo.head() {
        Ok(head) => head.peel_to_tree().map(Some),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) fn options() -> DiffOptions {
    let mut options = DiffOptions::new();
    options.indent_heuristic(true);
    options
}

/// `diff` with its renames paired with git's own defaults, as the GUI's `detect_renames`
/// pairs them.
pub(crate) fn paired(mut diff: Diff<'_>) -> Result<Diff<'_>, git2::Error> {
    diff.find_similar(Some(DiffFindOptions::new().renames(true)))?;

    Ok(diff)
}

/// The diff's files and the lines it added and removed.
fn changes(diff: &Diff<'_>) -> Result<Changes, git2::Error> {
    let totals = diff.stats()?;

    Ok(Changes {
        files: diff.deltas().map(|delta| changed_file(&delta)).collect(),
        insertions: totals.insertions(),
        deletions: totals.deletions(),
    })
}

/// The file a diff's `delta` changed, in the one mapping every file list shares.
fn changed_file(delta: &DiffDelta<'_>) -> ChangedFile {
    let status = match delta.status() {
        Delta::Added | Delta::Untracked => Status::Added,
        Delta::Deleted => Status::Deleted,
        Delta::Renamed => Status::Renamed,
        Delta::Typechange => Status::Typechange,
        _ => Status::Modified,
    };
    let path = |file: git2::DiffFile<'_>| RepoPath::from(file.path_bytes().unwrap_or_default());

    ChangedFile {
        path: path(delta.new_file()),
        old_path: (status == Status::Renamed).then(|| path(delta.old_file())),
        status,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{
        ChangedFile, Changes, Commit, Detail, RepoPath, Selection, Status, Uncommitted, commit,
        read, uncommitted,
    };
    use crate::fixture::{commit_files, conflict, fixture, stage, stage_move};

    fn file(path: &str, status: Status) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            old_path: None,
            status,
        }
    }

    #[test]
    fn a_path_that_is_not_utf_8_reads_with_a_replacement_character() {
        assert_eq!(RepoPath::from(&b"caf\xe9"[..]).to_string(), "caf\u{fffd}");
    }

    #[test]
    fn a_commit_carries_its_message_author_and_parents() {
        let (_dir, repo) = fixture();
        let first = commit_files(&repo, &[("a", Some("1\n"))], "first");
        let second = commit_files(
            &repo,
            &[("a", Some("2\n"))],
            "feat: two\n\nWhy it matters.\n",
        );

        let (detail, _) = commit(&repo, second).unwrap();

        assert_eq!(
            detail,
            Commit {
                oid: second.to_string(),
                summary: "feat: two".to_owned(),
                body: Some("Why it matters.".to_owned()),
                author_name: "Ada Lovelace".to_owned(),
                author_email: "ada@example.invalid".to_owned(),
                author_time: 90_000,
                author_offset_minutes: 60,
                parents: vec![first.to_string()],
            }
        );
    }

    #[test]
    fn a_commit_lists_the_files_it_changed_against_its_first_parent_with_line_counts() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[("kept", Some("1\n")), ("gone", Some("x\n"))],
            "first",
        );
        let second = commit_files(
            &repo,
            &[
                ("kept", Some("1\n2\n3\n")),
                ("new", Some("n\n")),
                ("gone", None),
            ],
            "second",
        );

        let (_, changes) = commit(&repo, second).unwrap();

        assert_eq!(
            changes,
            Changes {
                files: vec![
                    file("gone", Status::Deleted),
                    file("kept", Status::Modified),
                    file("new", Status::Added),
                ],
                insertions: 3,
                deletions: 1,
            }
        );
    }

    #[test]
    fn a_root_commit_lists_its_files_as_added() {
        let (_dir, repo) = fixture();
        let root = commit_files(&repo, &[("a", Some("1\n"))], "root");

        let (_, changes) = commit(&repo, root).unwrap();

        assert_eq!(changes.files, [file("a", Status::Added)]);
    }

    #[test]
    fn a_renamed_file_is_listed_once_naming_both_paths() {
        let (_dir, repo) = fixture();
        let contents = "the same lines\n".repeat(20);
        commit_files(&repo, &[("old", Some(&contents))], "first");
        let moved = commit_files(&repo, &[("old", None), ("new", Some(&contents))], "move");

        let (_, changes) = commit(&repo, moved).unwrap();

        assert_eq!(
            changes.files,
            [ChangedFile {
                path: "new".into(),
                old_path: Some("old".into()),
                status: Status::Renamed,
            }]
        );
    }

    #[test]
    fn uncommitted_changes_list_each_file_on_the_side_it_changed_on() {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[
                ("both", Some("1\n")),
                ("edited", Some("1\n")),
                ("staged", Some("1\n")),
            ],
            "first",
        );
        stage(&repo, &[("both", "2\n"), ("staged", "2\n")]);
        fs::write(dir.path().join("both"), "3\n").unwrap();
        fs::write(dir.path().join("edited"), "2\n").unwrap();
        fs::write(dir.path().join("untracked"), "u\n").unwrap();

        let uncommitted = uncommitted(&repo).unwrap();

        assert_eq!(
            uncommitted,
            Uncommitted {
                conflicted: Vec::new(),
                unstaged: vec![
                    file("both", Status::Modified),
                    file("edited", Status::Modified),
                    file("untracked", Status::Added),
                ],
                staged: vec![
                    file("both", Status::Modified),
                    file("staged", Status::Modified)
                ],
            }
        );
    }

    #[test]
    fn a_file_replaced_by_a_link_is_listed_as_a_typechange() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        fs::remove_file(dir.path().join("a")).unwrap();
        std::os::unix::fs::symlink("elsewhere", dir.path().join("a")).unwrap();

        let uncommitted = uncommitted(&repo).unwrap();

        assert_eq!(uncommitted.unstaged, [file("a", Status::Typechange)]);
    }

    #[test]
    fn a_file_staged_on_an_unborn_branch_is_listed_as_added() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("first", "1\n")]);

        let uncommitted = uncommitted(&repo).unwrap();

        assert_eq!(uncommitted.staged, [file("first", Status::Added)]);
    }

    #[test]
    fn a_staged_rename_is_listed_once_among_the_staged_files_naming_both_paths() {
        let (_dir, repo) = fixture();
        let contents = "the same lines\n".repeat(20);
        commit_files(&repo, &[("old", Some(&contents))], "first");
        stage_move(&repo, "old", "new");

        let uncommitted = uncommitted(&repo).unwrap();

        assert_eq!(
            uncommitted.staged,
            [ChangedFile {
                path: "new".into(),
                old_path: Some("old".into()),
                status: Status::Renamed,
            }]
        );
    }

    #[test]
    fn a_conflicted_file_is_listed_only_among_the_conflicts() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let uncommitted = uncommitted(&repo).unwrap();

        assert_eq!(
            uncommitted,
            Uncommitted {
                conflicted: vec![file("a", Status::Conflicted)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn reading_the_wip_row_reads_the_uncommitted_changes() {
        let (dir, repo) = fixture();
        fs::write(dir.path().join("draft"), "d\n").unwrap();

        let detail = read(&repo, &Selection::Wip).unwrap();

        assert_eq!(detail, Detail::Uncommitted(uncommitted(&repo).unwrap()));
    }

    #[test]
    fn reading_a_commit_row_reads_that_commit() {
        let (_dir, repo) = fixture();
        let root = commit_files(&repo, &[("a", Some("1\n"))], "root");

        let detail = read(&repo, &Selection::Commit(root.to_string())).unwrap();

        let (commit, changes) = commit(&repo, root).unwrap();
        assert_eq!(detail, Detail::Commit(commit, changes));
    }
}
