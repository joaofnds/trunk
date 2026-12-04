//! One changed file's diff, read as the GUI reads it (`diff_one_file`, `hunks_of` and
//! `diff_line_of` in `src-tauri/src/commands/diff.rs`, in the trunk repository at
//! 259699f).

use git2::{Patch, Repository};

use crate::detail::{self, Selection};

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
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub origin: Origin,
    /// The line's text, without its newline.
    pub content: String,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Context,
    Add,
    Delete,
    /// Git's note that a side ends without a newline.
    NoNewline,
}

/// The diff of the file at `file_path` in what `selection` shows. A path the selection did
/// not change has no hunks.
///
/// # Errors
///
/// Returns the git error when the diff or the file's patch will not build.
pub fn read(
    repo: &Repository,
    selection: &Selection,
    file_path: &str,
) -> Result<FileDiff, git2::Error> {
    let diff = detail::diff_of(repo, selection)?;
    let wanted = Some(file_path.as_bytes());
    let index = diff
        .deltas()
        .position(|delta| delta.new_file().path_bytes() == wanted)
        .or_else(|| {
            diff.deltas()
                .position(|delta| delta.old_file().path_bytes() == wanted)
        });
    let Some(index) = index else {
        return Ok(FileDiff::default());
    };
    let Some(patch) = Patch::from_diff(&diff, index)? else {
        return Ok(FileDiff::default());
    };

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
            lines,
        });
    }

    Ok(FileDiff { binary, hunks })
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
    let content = String::from_utf8_lossy(line.content());
    let (old_line, new_line) = if origin == Origin::NoNewline {
        (None, None)
    } else {
        (line.old_lineno(), line.new_lineno())
    };

    DiffLine {
        origin,
        content: content.trim_matches(['\n', '\r']).to_owned(),
        old_line,
        new_line,
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs;

    use super::{DiffLine, FileDiff, Hunk, Origin, read};
    use crate::detail::Selection;
    use crate::fixture::{commit_files, fixture};

    fn line(
        origin: Origin,
        content: &str,
        old_line: Option<u32>,
        new_line: Option<u32>,
    ) -> DiffLine {
        DiffLine {
            origin,
            content: content.to_owned(),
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
                    lines: vec![
                        line(Origin::Context, "four", Some(4), Some(4)),
                        line(Origin::Delete, "old", Some(5), None),
                        line(Origin::Add, "new", None, Some(5)),
                        line(Origin::NoNewline, "", None, None),
                    ],
                },
                Hunk {
                    header: "@@ -20 +20 @@".to_owned(),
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

        let diff = read(&repo, &Selection::Commit(second.to_string()), "a").unwrap();

        assert_eq!(
            diff,
            FileDiff {
                binary: false,
                hunks: vec![Hunk {
                    header: "@@ -1,3 +1,3 @@".to_owned(),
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
    fn a_renamed_file_shows_only_the_lines_its_move_changed() {
        let (_dir, repo) = fixture();
        let lines = (1..=20).fold(String::new(), |mut lines, n| {
            writeln!(lines, "line {n}").unwrap();
            lines
        });
        commit_files(&repo, &[("old", Some(&lines))], "first");
        let edited = lines.replace("line 20\n", "line twenty\n");
        let moved = commit_files(&repo, &[("old", None), ("new", Some(&edited))], "move");

        let diff = read(&repo, &Selection::Commit(moved.to_string()), "new").unwrap();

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
    fn an_untracked_file_in_the_wip_row_is_all_added() {
        let (dir, repo) = fixture();
        fs::write(dir.path().join("draft"), "a\nb\n").unwrap();

        let diff = read(&repo, &Selection::Wip, "draft").unwrap();

        assert_eq!(
            diff.hunks[0].lines,
            [
                line(Origin::Add, "a", None, Some(1)),
                line(Origin::Add, "b", None, Some(2)),
            ]
        );
    }

    #[test]
    fn a_binary_file_is_marked_binary_with_no_hunks() {
        let (dir, repo) = fixture();
        fs::write(dir.path().join("image"), [0_u8, 159, 146, 150, 0, 1]).unwrap();

        let diff = read(&repo, &Selection::Wip, "image").unwrap();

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

        let diff = read(&repo, &Selection::Commit(second.to_string()), "a").unwrap();

        assert_eq!(
            diff.hunks[0].lines.last(),
            Some(&line(
                Origin::NoNewline,
                "\\ No newline at end of file",
                None,
                None
            ))
        );
    }
}
