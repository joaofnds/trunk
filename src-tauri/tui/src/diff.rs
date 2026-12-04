//! One changed file's diff, read as the GUI reads it.
//!
//! See `diff_one_file`, `hunks_of`, `diff_line_of`, `unstaged_view_diff` and
//! `staged_view_diff` in `src-tauri/src/commands/diff.rs`, in the trunk repository at
//! 259699f.

use std::borrow::Cow;

use git2::{Diff, DiffOptions, Oid, Patch, Repository};

use crate::detail::{self, Changeset, RepoPath};

/// A file's hunks, or none for a binary file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileDiff {
    pub binary: bool,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
    /// The line each hunk starts on, as the diff is drawn: each hunk's header, then its
    /// lines.
    #[must_use]
    pub fn hunk_starts(&self) -> Vec<usize> {
        let mut starts = Vec::with_capacity(self.hunks.len());
        let mut line = 0;
        for hunk in &self.hunks {
            starts.push(line);
            line += 1 + hunk.lines.len();
        }

        starts
    }

    /// How many rows the diff is drawn in: each hunk's header, then its lines.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.hunks.iter().map(|hunk| 1 + hunk.lines.len()).sum()
    }

    /// The hunk whose header or lines, as the diff is drawn, are on `row`: none past the
    /// last.
    #[must_use]
    pub fn hunk_at(&self, row: usize) -> Option<&Hunk> {
        self.hunks
            .iter()
            .zip(self.hunk_starts())
            .find(|(hunk, start)| (*start..=start + hunk.lines.len()).contains(&row))
            .map(|(hunk, _)| hunk)
    }

    /// The line of the file as it is now that the diff shows first from `row` down, as
    /// the diff is drawn: none when no row from there has one.
    #[must_use]
    pub fn new_line_at(&self, row: usize) -> Option<u32> {
        let new_lines = self.hunks.iter().flat_map(|hunk| {
            let header = None;
            std::iter::once(header).chain(hunk.lines.iter().map(|line| line.new_line))
        });

        new_lines.skip(row).flatten().next()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// The `@@ -a,b +c,d @@` line, with the context git names after it.
    pub header: String,
    /// The line of the old side the hunk starts on.
    pub old_start: u32,
    pub lines: Vec<DiffLine>,
}

impl Hunk {
    /// Whether this is the hunk `shown` was, by the same lines starting on the same line
    /// of the old side. The old side is the one an edit elsewhere leaves in place, as the
    /// working tree changes under an unstaged diff and the index under a staged one.
    #[must_use]
    pub fn is_shown_as(&self, shown: &Self) -> bool {
        let same_line = |(line, shown): (&DiffLine, &DiffLine)| {
            line.origin == shown.origin && line.content == shown.content
        };

        self.old_start == shown.old_start
            && self.lines.len() == shown.lines.len()
            && self.lines.iter().zip(&shown.lines).all(same_line)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub origin: Origin,
    /// The line's bytes as git holds them, its newline included.
    pub content: Vec<u8>,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
}

impl DiffLine {
    /// The line to read, without its newline, with each byte sequence that is not UTF-8
    /// drawn as U+FFFD.
    #[must_use]
    pub fn text(&self) -> Cow<'_, str> {
        match String::from_utf8_lossy(&self.content) {
            Cow::Borrowed(text) => Cow::Borrowed(text.trim_matches(['\n', '\r'])),
            Cow::Owned(text) => Cow::Owned(text.trim_matches(['\n', '\r']).to_owned()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Context,
    Add,
    Delete,
    /// Git's note that a side ends without a newline.
    NoNewline,
}

/// The diff of the file at `file_path` in `changeset`. A path the changeset did not
/// change has no hunks.
///
/// # Errors
///
/// Returns the git error when the diff or the file's patch will not build.
pub fn read(
    repo: &Repository,
    changeset: &Changeset,
    file_path: &RepoPath,
) -> Result<FileDiff, git2::Error> {
    let diff = diff_of(repo, changeset, file_path)?;

    patch_of(&diff, file_path)?.map_or_else(|| Ok(FileDiff::default()), |patch| file_diff(&patch))
}

/// The patch of the file at `file_path` in `diff`, which names it on its new side or,
/// failing that, on its old side; none when `diff` did not change it.
pub(crate) fn patch_of<'r>(
    diff: &Diff<'r>,
    file_path: &RepoPath,
) -> Result<Option<Patch<'r>>, git2::Error> {
    let wanted = Some(file_path.as_bytes());
    let index = diff
        .deltas()
        .position(|delta| delta.new_file().path_bytes() == wanted)
        .or_else(|| {
            diff.deltas()
                .position(|delta| delta.old_file().path_bytes() == wanted)
        });

    index.map_or(Ok(None), |index| Patch::from_diff(diff, index))
}

/// The hunks `patch` holds, or none for a binary file.
pub(crate) fn file_diff(patch: &Patch<'_>) -> Result<FileDiff, git2::Error> {
    // The delta learns it is binary only once the patch has loaded its content.
    let delta = patch.delta();
    let binary = delta.old_file().is_binary() || delta.new_file().is_binary();
    let mut hunks = Vec::with_capacity(patch.num_hunks());
    for hunk_index in 0..patch.num_hunks() {
        let (hunk, line_count) = patch.hunk(hunk_index)?;
        let lines = (0..line_count)
            .map(|line_index| Ok(line_of(&patch.line_in_hunk(hunk_index, line_index)?)))
            .collect::<Result<_, git2::Error>>()?;
        hunks.push(Hunk {
            header: String::from_utf8_lossy(hunk.header()).trim_end().to_owned(),
            old_start: hunk.old_start(),
            lines,
        });
    }

    Ok(FileDiff { binary, hunks })
}

/// The diff `changeset` shows the file at `file_path` in. The staged and commit diffs
/// hold every file, as a pathspec would leave a rename's old side out before its pairing.
pub(crate) fn diff_of<'r>(
    repo: &'r Repository,
    changeset: &Changeset,
    file_path: &RepoPath,
) -> Result<Diff<'r>, git2::Error> {
    match changeset {
        Changeset::Commit(oid) => {
            detail::commit_diff(repo, &repo.find_commit(Oid::from_str(oid)?)?)
        }
        Changeset::Conflicted => repo.diff_tree_to_workdir(
            detail::head_tree(repo)?.as_ref(),
            Some(&mut workdir_options(file_path)),
        ),
        Changeset::Unstaged => {
            repo.diff_index_to_workdir(None, Some(&mut workdir_options(file_path)))
        }
        Changeset::Staged => detail::paired(repo.diff_tree_to_index(
            detail::head_tree(repo)?.as_ref(),
            None,
            Some(&mut detail::options()),
        )?),
    }
}

/// The options for the working tree's side of the file at `file_path`, untracked content
/// included, as the GUI's `workdir_diff_opts`.
fn workdir_options(file_path: &RepoPath) -> DiffOptions {
    let mut options = detail::options();
    options
        .pathspec(file_path.as_bytes())
        .disable_pathspec_match(true)
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);

    options
}

/// One line of a hunk. Git numbers its no-newline notes too, but they are no line of
/// the file, so they carry none.
fn line_of(line: &git2::DiffLine<'_>) -> DiffLine {
    let origin = match line.origin() {
        '+' => Origin::Add,
        '-' => Origin::Delete,
        '<' | '>' | '=' => Origin::NoNewline,
        _ => Origin::Context,
    };
    let (old_line, new_line) = if origin == Origin::NoNewline {
        (None, None)
    } else {
        (line.old_lineno(), line.new_lineno())
    };

    DiffLine {
        origin,
        content: line.content().to_vec(),
        old_line,
        new_line,
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs;

    use super::{DiffLine, FileDiff, Hunk, Origin, read};
    use crate::detail::{self, Changeset};
    use crate::fixture::{commit_files, conflict, fixture, stage, stage_unwritten};

    fn line(
        origin: Origin,
        content: &str,
        old_line: Option<u32>,
        new_line: Option<u32>,
    ) -> DiffLine {
        DiffLine {
            origin,
            content: format!("{content}\n").into_bytes(),
            old_line,
            new_line,
        }
    }

    /// Two hunks: the first keeps line 4, deletes a line and adds line 5; the second
    /// keeps line 20. Drawn, they are rows 0 to 4 and 5 to 6.
    fn two_hunks() -> FileDiff {
        FileDiff {
            binary: false,
            hunks: vec![
                Hunk {
                    header: "@@ -4,2 +4,2 @@".to_owned(),
                    old_start: 4,
                    lines: vec![
                        line(Origin::Context, "four", Some(4), Some(4)),
                        line(Origin::Delete, "old", Some(5), None),
                        line(Origin::Add, "new", None, Some(5)),
                        line(Origin::NoNewline, "", None, None),
                    ],
                },
                Hunk {
                    header: "@@ -20 +20 @@".to_owned(),
                    old_start: 20,
                    lines: vec![line(Origin::Context, "twenty", Some(20), Some(20))],
                },
            ],
        }
    }

    macro_rules! line_at_cases {
        ($($name:ident: $row:expr => $line:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(two_hunks().new_line_at($row), $line);
            }
        )*};
    }

    line_at_cases! {
        a_kept_line_is_at_its_new_number: 1 => Some(4),
        an_added_line_is_at_its_new_number: 3 => Some(5),
        a_hunk_header_is_at_its_first_new_line: 0 => Some(4),
        a_deleted_line_is_at_the_new_line_after_it: 2 => Some(5),
        a_row_with_no_new_line_left_in_its_hunk_is_at_the_next_hunks: 4 => Some(20),
        a_row_past_the_diff_is_at_no_line: 7 => None,
    }

    #[test]
    fn a_commits_file_diff_numbers_each_line_on_the_side_it_belongs_to() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\ntwo\nthree\n"))], "first");
        let second = commit_files(&repo, &[("a", Some("one\n2\nthree\n"))], "second");

        let diff = read(&repo, &Changeset::Commit(second.to_string()), &"a".into()).unwrap();

        assert_eq!(
            diff,
            FileDiff {
                binary: false,
                hunks: vec![Hunk {
                    header: "@@ -1,3 +1,3 @@".to_owned(),
                    old_start: 1,
                    lines: vec![
                        line(Origin::Context, "one", Some(1), Some(1)),
                        line(Origin::Delete, "two", Some(2), None),
                        line(Origin::Add, "2", None, Some(2)),
                        line(Origin::Context, "three", Some(3), Some(3)),
                    ],
                }],
            }
        );
    }

    #[test]
    fn a_file_whose_name_is_not_utf_8_shows_its_diff() {
        let (_dir, repo) = fixture();
        stage_unwritten(&repo, b"caf\xe9", "menu\n");
        let file = &detail::uncommitted(&repo).unwrap().staged[0];

        let diff = read(&repo, &Changeset::Staged, &file.path).unwrap();

        assert_eq!(
            diff.hunks[0].lines,
            [line(Origin::Add, "menu", None, Some(1))]
        );
    }

    #[test]
    fn a_renamed_file_shows_only_the_lines_its_move_changed() {
        let (_dir, repo) = fixture();
        let lines = (1..=20).fold(String::new(), |mut lines, n| {
            writeln!(lines, "line {n}").unwrap();
            lines
        });
        commit_files(&repo, &[("old", Some(&lines))], "first");
        let edited = lines.replace("line 20\n", "line twenty\n");
        let moved = commit_files(&repo, &[("old", None), ("new", Some(&edited))], "move");

        let diff = read(&repo, &Changeset::Commit(moved.to_string()), &"new".into()).unwrap();

        let changed: Vec<&DiffLine> = diff.hunks[0]
            .lines
            .iter()
            .filter(|line| line.origin != Origin::Context)
            .collect();
        assert_eq!(
            changed,
            [
                &line(Origin::Delete, "line 20", Some(20), None),
                &line(Origin::Add, "line twenty", None, Some(20)),
            ]
        );
    }

    #[test]
    fn an_untracked_file_is_all_added_among_the_unstaged_changes() {
        let (dir, repo) = fixture();
        fs::write(dir.path().join("draft"), "a\nb\n").unwrap();

        let diff = read(&repo, &Changeset::Unstaged, &"draft".into()).unwrap();

        assert_eq!(
            diff.hunks[0].lines,
            [
                line(Origin::Add, "a", None, Some(1)),
                line(Origin::Add, "b", None, Some(2)),
            ]
        );
    }

    /// Changes `a` from "one" to "staged" in the index and to "unstaged" in the working
    /// tree.
    fn changed_on_both_sides() -> (tempfile::TempDir, git2::Repository) {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\n"))], "first");
        stage(&repo, &[("a", "staged\n")]);
        fs::write(dir.path().join("a"), "unstaged\n").unwrap();

        (dir, repo)
    }

    macro_rules! side_cases {
        ($($name:ident: $changeset:expr => $removed:expr, $added:expr,)*) => {$(
            #[test]
            fn $name() {
                let (_dir, repo) = changed_on_both_sides();

                let diff = read(&repo, &$changeset, &"a".into()).unwrap();

                assert_eq!(
                    diff.hunks[0].lines,
                    [
                        line(Origin::Delete, $removed, Some(1), None),
                        line(Origin::Add, $added, None, Some(1)),
                    ]
                );
            }
        )*};
    }

    side_cases! {
        the_unstaged_diff_shows_what_the_working_tree_holds_that_the_index_does_not:
            Changeset::Unstaged => "staged", "unstaged",
        the_staged_diff_shows_what_the_index_holds_that_head_does_not:
            Changeset::Staged => "one", "staged",
    }

    #[test]
    fn a_file_staged_on_an_unborn_branch_is_all_added() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("a", "one\n")]);

        let diff = read(&repo, &Changeset::Staged, &"a".into()).unwrap();

        assert_eq!(
            diff.hunks[0].lines,
            [line(Origin::Add, "one", None, Some(1))]
        );
    }

    #[test]
    fn a_staged_diff_whose_head_will_not_read_fails() {
        let (dir, repo) = fixture();
        stage(&repo, &[("a", "one\n")]);
        fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/a..b\n").unwrap();

        let read = read(&repo, &Changeset::Staged, &"a".into());

        assert!(read.is_err(), "{read:?}");
    }

    #[test]
    fn a_staged_rename_shows_only_the_lines_its_move_changed() {
        let (dir, repo) = fixture();
        let lines = (1..=20).fold(String::new(), |mut lines, n| {
            writeln!(lines, "line {n}").unwrap();
            lines
        });
        commit_files(&repo, &[("old", Some(&lines))], "first");
        fs::remove_file(dir.path().join("old")).unwrap();
        let mut index = repo.index().unwrap();
        index.remove_path(std::path::Path::new("old")).unwrap();
        index.write().unwrap();
        stage(
            &repo,
            &[("new", &lines.replace("line 20\n", "line twenty\n"))],
        );

        let diff = read(&repo, &Changeset::Staged, &"new".into()).unwrap();

        let changed: Vec<&DiffLine> = diff.hunks[0]
            .lines
            .iter()
            .filter(|line| line.origin != Origin::Context)
            .collect();
        assert_eq!(
            changed,
            [
                &line(Origin::Delete, "line 20", Some(20), None),
                &line(Origin::Add, "line twenty", None, Some(20)),
            ]
        );
    }

    #[test]
    fn a_conflicted_file_shows_its_conflict_against_head() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

        let diff = read(&repo, &Changeset::Conflicted, &"a".into()).unwrap();

        let first_added = diff.hunks[0]
            .lines
            .iter()
            .find(|line| line.origin == Origin::Add);
        assert_eq!(
            first_added.map(DiffLine::text).as_deref(),
            Some("<<<<<<< HEAD")
        );
    }

    #[test]
    fn a_binary_file_is_marked_binary_with_no_hunks() {
        let (dir, repo) = fixture();
        fs::write(dir.path().join("image"), [0_u8, 159, 146, 150, 0, 1]).unwrap();

        let diff = read(&repo, &Changeset::Unstaged, &"image".into()).unwrap();

        assert_eq!(
            diff,
            FileDiff {
                binary: true,
                hunks: Vec::new(),
            }
        );
    }

    #[test]
    fn a_missing_final_newline_is_noted_on_no_line_of_the_file() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\n"))], "first");
        let second = commit_files(&repo, &[("a", Some("one\ntwo"))], "second");

        let diff = read(&repo, &Changeset::Commit(second.to_string()), &"a".into()).unwrap();

        assert_eq!(
            diff.hunks[0].lines.last(),
            Some(&DiffLine {
                origin: Origin::NoNewline,
                content: b"\n\\ No newline at end of file\n".to_vec(),
                old_line: None,
                new_line: None,
            })
        );
    }
}
