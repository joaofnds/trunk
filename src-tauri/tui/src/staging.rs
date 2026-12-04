//! Moves a file's changes between the working tree and the index through
//! `trunk_git::staging`: a whole file, or the hunk of its diff the reader was shown.

use std::fmt;

use git2::Repository;
use trunk_git::diff::Hunk;
use trunk_git::error::TrunkError;
use trunk_git::staging::{stage_lines, stage_paths, unstage_lines, unstage_paths};

use crate::detail::RepoPath;
use crate::diff::view_options;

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
            Self::Stage(Part::File(path)) => Ok(stage_paths(repo, &[path.as_bytes()])?),
            Self::Stage(Part::Hunk(path, shown)) => stage_hunk(repo, path, shown),
            Self::Unstage(Part::File(path)) => Ok(unstage_paths(repo, &[path.as_bytes()])?),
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
    /// Git's or the system's own reason, such as another git holding `index.lock`.
    Git(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflicted => formatter.write_str("it has a conflict now"),
            Self::Collides => formatter
                .write_str("it collides with another path in the index, which has to move first"),
            Self::Stale => formatter.write_str("the file changed since its diff was shown"),
            Self::Git(reason) => formatter.write_str(reason),
        }
    }
}

impl From<TrunkError> for Refusal {
    fn from(error: TrunkError) -> Self {
        match error.code.as_str() {
            "file_conflicted" => Self::Conflicted,
            "index_conflict" => Self::Collides,
            "stale_hunk" => Self::Stale,
            _ => Self::Git(error.message),
        }
    }
}

/// Stages the hunk `shown` of the unstaged diff of the file at `path`, and nothing else
/// of the file.
fn stage_hunk(repo: &Repository, path: &RepoPath, shown: &Hunk) -> Result<(), Refusal> {
    Ok(stage_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        &shown.changed_lines(),
        &view_options(),
    )?)
}

/// Unstages the hunk `shown` of the staged diff of the file at `path`, and nothing else
/// of the file.
fn unstage_hunk(repo: &Repository, path: &RepoPath, shown: &Hunk) -> Result<(), Refusal> {
    Ok(unstage_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        &shown.changed_lines(),
        &view_options(),
    )?)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use git2::Repository;
    use trunk_git::diff::Hunk;
    use trunk_git::staging::stage_paths;

    use super::{Part, Refusal, Staging};
    use crate::detail::{ChangedFile, Changeset, Status, Uncommitted, uncommitted};
    use crate::diff;
    use crate::fixture::{commit_files, conflict, fixture, stage};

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

    /// What the index on disk holds for the file `path`.
    fn staged_text(repo: &Repository, path: &str) -> String {
        let mut index = repo.index().unwrap();
        index.read(true).unwrap();
        let entry = index.get_path(Path::new(path), 0).unwrap();

        String::from_utf8(repo.find_blob(entry.id).unwrap().content().to_vec()).unwrap()
    }

    fn file(path: &str, status: Status) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            old_path: None,
            status,
        }
    }

    #[test]
    fn staging_a_file_moves_its_change_to_the_staged_side() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        fs::write(dir.path().join("a"), "2\n").unwrap();

        Staging::Stage(Part::File("a".into())).run(&repo).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                staged: vec![file("a", Status::Modified)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn unstaging_a_file_moves_its_change_back_to_the_unstaged_side() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))], "first");
        stage(&repo, &[("a", "2\n")]);

        Staging::Unstage(Part::File("a".into())).run(&repo).unwrap();

        assert_eq!(
            uncommitted(&repo).unwrap(),
            Uncommitted {
                unstaged: vec![file("a", Status::Modified)],
                ..Uncommitted::default()
            }
        );
    }

    #[test]
    fn staging_a_file_with_a_conflict_is_refused_as_conflicted() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let staged = Staging::Stage(Part::File("a".into())).run(&repo);

        assert_eq!(staged, Err(Refusal::Conflicted));
    }

    #[test]
    fn staging_a_file_that_would_drop_another_path_is_refused_as_colliding() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("item", Some("1\n"))], "first");
        replace_with_a_directory(dir.path(), "item");

        let staged = Staging::Stage(Part::File("item/nested".into())).run(&repo);

        assert_eq!(staged, Err(Refusal::Collides));
    }

    #[test]
    fn staging_in_a_repository_with_no_working_tree_is_refused_with_gits_reason() {
        let dir = tempfile::TempDir::new().unwrap();
        let repo = Repository::init_bare(dir.path()).unwrap();

        let staged = Staging::Stage(Part::File("a".into())).run(&repo);

        assert_eq!(
            staged,
            Err(Refusal::Git("Cannot stage in a bare repository".to_owned()))
        );
    }

    #[test]
    fn staging_a_hunk_stages_its_lines_alone() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
        fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
        let first = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);

        Staging::Stage(Part::Hunk("a".into(), first))
            .run(&repo)
            .unwrap();

        assert_eq!(staged_text(&repo, "a"), numbered(&[2]));
    }

    #[test]
    fn unstaging_a_hunk_unstages_its_lines_alone() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
        fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
        stage_paths(&repo, &["a"]).unwrap();
        let first = shown_hunk(&repo, &Changeset::Staged, "a", 0);

        Staging::Unstage(Part::Hunk("a".into(), first))
            .run(&repo)
            .unwrap();

        assert_eq!(staged_text(&repo, "a"), numbered(&[29]));
    }

    #[test]
    fn staging_a_hunk_the_file_no_longer_has_is_refused_as_stale() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("hello\n"))], "first");
        fs::write(dir.path().join("a"), "changed\n").unwrap();
        let shown = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);
        fs::write(dir.path().join("a"), "changed again\n").unwrap();

        let staged = Staging::Stage(Part::Hunk("a".into(), shown)).run(&repo);

        assert_eq!(staged, Err(Refusal::Stale));
    }
}
