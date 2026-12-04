//! What the detail pane shows for the selected row.
//!
//! It reads them as the GUI does (`get_commit_detail_inner`, `commit_diff` and `file_metadata_list` in
//! `src-tauri/src/commands/diff.rs`, and `src/lib/file-status.ts`, in the trunk repository
//! at 259699f).

use git2::{Delta, Diff, DiffFindOptions, DiffOptions, Oid, Repository};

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
    Uncommitted(Changes),
    Commit(Commit, Changes),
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
    pub path: String,
    /// Where a renamed file's content came from.
    pub old_path: Option<String>,
    pub status: Status,
}

/// A file's change in the GUI's file lists, which fold git's other kinds into these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Added,
    Modified,
    Deleted,
    Renamed,
    Typechange,
}

/// The commit `oid` and its changes against its first parent, or against nothing for a
/// root commit.
///
/// # Errors
///
/// Returns the git error when the commit, its trees or its diff will not read.
pub fn commit(repo: &Repository, oid: Oid) -> Result<(Commit, Changes), git2::Error> {
    let commit = repo.find_commit(oid)?;
    let tree = commit.tree()?;
    let parent_tree = if commit.parent_count() == 0 {
        None
    } else {
        Some(commit.parent(0)?.tree()?)
    };
    let diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), Some(&mut options()))?;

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

    Ok((detail, changes(diff)?))
}

/// The working tree's changes against HEAD, staged or not, untracked files included.
///
/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn uncommitted(repo: &Repository) -> Result<Changes, git2::Error> {
    let head = match repo.head() {
        Ok(head) => Some(head.peel_to_tree()?),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => None,
        Err(error) => return Err(error),
    };
    let mut options = options();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);
    let diff = repo.diff_tree_to_workdir_with_index(head.as_ref(), Some(&mut options))?;

    changes(diff)
}

fn options() -> DiffOptions {
    let mut options = DiffOptions::new();
    options.indent_heuristic(true);
    options
}

/// The diff's files, renames paired with git's own defaults as the GUI pairs them.
fn changes(mut diff: Diff<'_>) -> Result<Changes, git2::Error> {
    diff.find_similar(Some(
        DiffFindOptions::new().renames(true).for_untracked(true),
    ))?;
    let totals = diff.stats()?;
    let files = diff
        .deltas()
        .map(|delta| {
            let status = match delta.status() {
                Delta::Added | Delta::Untracked => Status::Added,
                Delta::Deleted => Status::Deleted,
                Delta::Renamed => Status::Renamed,
                Delta::Typechange => Status::Typechange,
                _ => Status::Modified,
            };
            let path = |file: git2::DiffFile<'_>| {
                String::from_utf8_lossy(file.path_bytes().unwrap_or_default()).into_owned()
            };
            ChangedFile {
                path: path(delta.new_file()),
                old_path: (status == Status::Renamed).then(|| path(delta.old_file())),
                status,
            }
        })
        .collect();

    Ok(Changes {
        files,
        insertions: totals.insertions(),
        deletions: totals.deletions(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use git2::{Oid, Repository, Signature, Time};
    use tempfile::TempDir;

    use super::{
        ChangedFile, Changes, Commit, Detail, Selection, Status, commit, read, uncommitted,
    };

    fn signature() -> Signature<'static> {
        Signature::new(
            "Ada Lovelace",
            "ada@example.invalid",
            &Time::new(90_000, 60),
        )
        .unwrap()
    }

    fn fixture() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();

        (dir, repo)
    }

    /// Writes each `(name, Some(contents))`, removes each `(name, None)`, stages it all
    /// and commits it on HEAD with `message`.
    fn commit_files(repo: &Repository, files: &[(&str, Option<&str>)], message: &str) -> Oid {
        let workdir = repo.workdir().unwrap();
        let mut index = repo.index().unwrap();
        for &(name, contents) in files {
            if let Some(contents) = contents {
                fs::write(workdir.join(name), contents).unwrap();
                index.add_path(Path::new(name)).unwrap();
            } else {
                fs::remove_file(workdir.join(name)).unwrap();
                index.remove_path(Path::new(name)).unwrap();
            }
        }
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

        repo.commit(
            Some("HEAD"),
            &signature(),
            &signature(),
            message,
            &tree,
            &parents,
        )
        .unwrap()
    }

    fn file(path: &str, status: Status) -> ChangedFile {
        ChangedFile {
            path: path.to_owned(),
            old_path: None,
            status,
        }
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
                path: "new".to_owned(),
                old_path: Some("old".to_owned()),
                status: Status::Renamed,
            }]
        );
    }

    #[test]
    fn uncommitted_changes_list_staged_unstaged_and_untracked_files() {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[("edited", Some("1\n")), ("staged", Some("1\n"))],
            "first",
        );
        fs::write(dir.path().join("edited"), "1\n2\n").unwrap();
        fs::write(dir.path().join("staged"), "2\n").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("staged")).unwrap();
        index.write().unwrap();
        fs::write(dir.path().join("untracked"), "u\n").unwrap();

        let changes = uncommitted(&repo).unwrap();

        assert_eq!(
            changes,
            Changes {
                files: vec![
                    file("edited", Status::Modified),
                    file("staged", Status::Modified),
                    file("untracked", Status::Added),
                ],
                insertions: 3,
                deletions: 1,
            }
        );
    }

    #[test]
    fn uncommitted_changes_on_an_unborn_branch_are_all_added() {
        let (dir, repo) = fixture();
        fs::write(dir.path().join("first"), "1\n").unwrap();

        let changes = uncommitted(&repo).unwrap();

        assert_eq!(changes.files, [file("first", Status::Added)]);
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
