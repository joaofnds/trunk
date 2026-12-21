//! Where each line of a shown file comes from, above the newest commit.

use git2::Oid;

use crate::diff::new_diff_options;
use crate::error::TrunkError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UncommittedChange {
    Staged,
    Unstaged,
    Untracked,
    Stashed,
    KeptByReview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryStart {
    pub(crate) commit: Oid,
    pub(crate) path: String,
    pub(crate) text: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncommittedVersion {
    pub(crate) text: Vec<u8>,
    pub(crate) change: UncommittedChange,
    pub(crate) below: Vec<Version>,
}

/// A version of a file: a history start, or a version an uncommitted change made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Version {
    Start(HistoryStart),
    Uncommitted(UncommittedVersion),
}

/// Why a shown file's lines have no origin Trunk can name, said instead of a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// Binary by the rule the diff views follow: libgit2's content check, or the
    /// `binary` and `-diff` attributes, with a set `diff` forcing text.
    Binary,
    /// A submodule, whose side is a commit and has no lines.
    Submodule,
    /// A symbolic link, whose own side has no lines. A view that follows the link
    /// asks for the target's path instead.
    Symlink,
    /// The shown path, or the path of a version below, is not UTF-8, which the
    /// line origin's paths cannot carry.
    PathNotUtf8,
    /// A version over [`MAX_TEXT_BYTES`] or [`MAX_LINES`].
    TooLarge,
    /// A conflicted path, whose lines only the merge editor draws.
    Conflicted,
    /// A working-tree file with a `filter=` driver, Git LFS among them, which
    /// libgit2 does not run.
    FilterDriver,
    /// A working-tree file with a `working-tree-encoding`, which libgit2 does not
    /// decode.
    WorkingTreeEncoding,
    /// An `ident` working-tree file libgit2 cleans differently from git. libgit2
    /// collapses only the first `$Id` in a file, through the next `$` on any line,
    /// and skips a file it guesses is binary. git collapses every `$Id: … $` that
    /// closes on its own line.
    IdentCleanedDifferently,
    /// A working-tree file whose checkout form holds another count of lines than the
    /// form Git stores, so a line of one is not the same line of the other.
    CheckoutLinesDiffer,
}

/// The largest version the line origin reads, 64 MiB.
///
/// A working-tree file that size with 1.95 million lines walked in about 0.8 s and peaked near 600 MB, the
/// measuring test's own copies of the text included.
pub const MAX_TEXT_BYTES: u64 = 64 * 1024 * 1024;

/// The most lines a version the line origin walks may have. A working-tree file of
/// 2 million short lines walks through its two diffs in about 140 MB, where 64 MiB of
/// two-byte lines would take over 2 GB.
pub const MAX_LINES: u32 = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginOptions {
    pub ignore_whitespace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineOrigin {
    Held {
        commit: Oid,
        path: String,
        line: u32,
    },
    Written(UncommittedChange),
}

/// Every line's origin, stored so a line costs two numbers whatever its path. Each
/// history start's commit and path are kept once and lines point at them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineOrigins {
    starts: Vec<(Oid, String)>,
    lines: Vec<Origin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Held { start: u32, line: u32 },
    Written(UncommittedChange),
}

impl LineOrigins {
    #[must_use]
    pub const fn len(&self) -> usize {
        self.lines.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Each line's origin, first line first.
    pub fn iter(&self) -> impl Iterator<Item = LineOrigin> + '_ {
        self.lines.iter().map(|origin| match *origin {
            Origin::Held { start, line } => {
                let (commit, path) = &self.starts[start as usize];
                LineOrigin::Held {
                    commit: *commit,
                    path: path.clone(),
                    line,
                }
            }
            Origin::Written(change) => LineOrigin::Written(change),
        })
    }
}

impl Version {
    /// The version's id, the blob id of its text. For the working tree it equals the
    /// id libgit2's diff reports, and writes nothing.
    ///
    /// # Errors
    ///
    /// Returns libgit2's error when it cannot hash the text.
    pub fn id(&self) -> Result<Oid, TrunkError> {
        Ok(Oid::hash_object(git2::ObjectType::Blob, self.text())?)
    }

    /// How many lines the version has, as libgit2 counts them.
    #[must_use]
    pub fn line_count(&self) -> u32 {
        line_count(self.text())
    }

    /// The version's text, in the form Git stores it.
    #[must_use]
    pub fn text(&self) -> &[u8] {
        match self {
            Self::Start(start) => &start.text,
            Self::Uncommitted(version) => &version.text,
        }
    }

    fn origins(&self, options: OriginOptions) -> Result<LineOrigins, TrunkError> {
        match self {
            Self::Start(start) => Ok(LineOrigins {
                starts: vec![(start.commit, start.path.clone())],
                lines: (1..=line_count(&start.text))
                    .map(|line| Origin::Held { start: 0, line })
                    .collect(),
            }),
            Self::Uncommitted(version) => uncommitted_origins(version, options),
        }
    }
}

/// Each line of `version`: held by its start, or, above one, by the first version
/// below that keeps it, or written by the version's own change when none does.
///
/// # Errors
///
/// Returns libgit2's error when a diff cannot be computed.
pub fn line_origins(version: &Version, options: OriginOptions) -> Result<LineOrigins, TrunkError> {
    version.origins(options)
}

fn uncommitted_origins(
    version: &UncommittedVersion,
    options: OriginOptions,
) -> Result<LineOrigins, TrunkError> {
    let mut starts = Vec::new();
    let mut lines: Vec<Option<Origin>> = vec![None; line_count(&version.text) as usize];

    for below in &version.below {
        let kept = kept_lines(below.text(), &version.text, options)?;
        let below_origins = below.origins(options)?;
        let shift = u32::try_from(starts.len()).unwrap_or(u32::MAX);
        starts.extend(below_origins.starts);
        for (origin, kept_as) in lines.iter_mut().zip(kept) {
            if let (None, Some(line)) = (&origin, kept_as) {
                *origin = Some(match below_origins.lines[line as usize - 1] {
                    Origin::Held { start, line } => Origin::Held {
                        start: start + shift,
                        line,
                    },
                    written @ Origin::Written(_) => written,
                });
            }
        }
    }

    Ok(LineOrigins {
        starts,
        lines: lines
            .into_iter()
            .map(|origin| origin.unwrap_or(Origin::Written(version.change)))
            .collect(),
    })
}

/// For each line of `new`, the line of `old` it keeps, or `None` where the diff
/// adds it.
fn kept_lines(
    old: &[u8],
    new: &[u8],
    options: OriginOptions,
) -> Result<Vec<Option<u32>>, TrunkError> {
    let hunks = hunks(old, new, options)?;

    let new_count = line_count(new);
    let mut kept = Vec::with_capacity(new_count as usize);
    let mut old_line = 1;
    let mut new_line = 1;
    for hunk in &hunks {
        while new_line < hunk.new_first() {
            kept.push(Some(old_line));
            old_line += 1;
            new_line += 1;
        }
        for _ in 0..hunk.new_lines {
            kept.push(None);
            new_line += 1;
        }
        old_line = hunk.old_first() + hunk.old_lines;
    }
    while new_line <= new_count {
        kept.push(Some(old_line));
        old_line += 1;
        new_line += 1;
    }

    Ok(kept)
}

/// One run of changed lines between two versions, numbered as libgit2 numbers a
/// hunk: an empty side's start is the line before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hunk {
    pub(crate) old_start: u32,
    pub(crate) old_lines: u32,
    pub(crate) new_start: u32,
    pub(crate) new_lines: u32,
}

impl Hunk {
    /// The first old line the hunk covers, or the line after an empty side.
    pub(crate) const fn old_first(&self) -> u32 {
        first_line_of(self.old_start, self.old_lines)
    }

    /// The first new line the hunk covers, or the line after an empty side.
    pub(crate) const fn new_first(&self) -> u32 {
        first_line_of(self.new_start, self.new_lines)
    }
}

/// The hunks of the diff from `old` to `new` that the views draw, with no context
/// and no lines between hunks, so each hunk holds only changed lines.
pub(crate) fn hunks(
    old: &[u8],
    new: &[u8],
    options: OriginOptions,
) -> Result<Vec<Hunk>, TrunkError> {
    let mut opts = new_diff_options();
    opts.context_lines(0);
    opts.interhunk_lines(0);
    opts.force_text(true);
    opts.ignore_whitespace(options.ignore_whitespace);
    let patch = git2::Patch::from_buffers(old, None, new, None, Some(&mut opts))?;

    (0..patch.num_hunks())
        .map(|index| {
            let (hunk, _) = patch.hunk(index)?;
            Ok(Hunk {
                old_start: hunk.old_start(),
                old_lines: hunk.old_lines(),
                new_start: hunk.new_start(),
                new_lines: hunk.new_lines(),
            })
        })
        .collect()
}

/// The first line a hunk side covers. An empty side names the line before it.
const fn first_line_of(start: u32, lines: u32) -> u32 {
    if lines == 0 { start + 1 } else { start }
}

/// Lines as libgit2 counts them: a last line without a newline still counts.
pub(crate) fn line_count(text: &[u8]) -> u32 {
    let terminated = text.strip_suffix(b"\n").unwrap_or(text);
    let lines = if text.is_empty() {
        0
    } else {
        terminated.split(|byte| *byte == b'\n').count()
    };
    u32::try_from(lines).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use git2::Oid;

    use super::{
        HistoryStart, LineOrigin, OriginOptions, UncommittedChange, UncommittedVersion, Version,
        line_origins,
    };

    const EXACT: OriginOptions = OriginOptions {
        ignore_whitespace: false,
    };

    fn head(text: &str) -> Version {
        Version::Start(HistoryStart {
            commit: Oid::from_str("1111111111111111111111111111111111111111").unwrap(),
            path: "f".to_owned(),
            text: text.as_bytes().to_vec(),
        })
    }

    fn working_tree(text: &str, below: Vec<Version>) -> Version {
        Version::Uncommitted(UncommittedVersion {
            text: text.as_bytes().to_vec(),
            change: UncommittedChange::Unstaged,
            below,
        })
    }

    const IGNORING_WHITESPACE: OriginOptions = OriginOptions {
        ignore_whitespace: true,
    };

    fn merge_head(text: &str) -> Version {
        Version::Start(HistoryStart {
            commit: Oid::from_str("2222222222222222222222222222222222222222").unwrap(),
            path: "f".to_owned(),
            text: text.as_bytes().to_vec(),
        })
    }

    fn index(text: &str, below: Vec<Version>) -> Version {
        Version::Uncommitted(UncommittedVersion {
            text: text.as_bytes().to_vec(),
            change: UncommittedChange::Staged,
            below,
        })
    }

    fn held_by_head(line: u32) -> LineOrigin {
        LineOrigin::Held {
            commit: Oid::from_str("1111111111111111111111111111111111111111").unwrap(),
            path: "f".to_owned(),
            line,
        }
    }

    fn held_by_merge_head(line: u32) -> LineOrigin {
        LineOrigin::Held {
            commit: Oid::from_str("2222222222222222222222222222222222222222").unwrap(),
            path: "f".to_owned(),
            line,
        }
    }

    const UNSTAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Unstaged);
    const STAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Staged);

    #[test]
    fn holds_every_line_of_an_unchanged_file_on_its_start() {
        let shown = working_tree("a\nb\n", vec![head("a\nb\n")]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![held_by_head(1), held_by_head(2)]);
    }

    #[test]
    fn writes_a_line_added_in_the_working_tree_by_unstaged() {
        let shown = working_tree("a\nnew\nb\n", vec![index("a\nb\n", vec![head("a\nb\n")])]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![held_by_head(1), UNSTAGED, held_by_head(2)]);
    }

    #[test]
    fn writes_a_staged_line_by_staged() {
        let shown = working_tree(
            "a\nnew\nb\n",
            vec![index("a\nnew\nb\n", vec![head("a\nb\n")])],
        );

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![held_by_head(1), STAGED, held_by_head(2)]);
    }

    #[test]
    fn reaches_the_start_through_the_index_for_a_line_the_working_tree_moved() {
        let shown = working_tree("b\na\n", vec![index("a\n", vec![head("a\nb\n")])]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![UNSTAGED, held_by_head(1)]);
    }

    #[test]
    fn writes_a_locally_reverted_line_by_the_change_that_reverted_it() {
        let shown = working_tree("a\n", vec![index("A\n", vec![head("a\n")])]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![UNSTAGED]);
    }

    #[test]
    fn writes_every_line_of_a_version_with_nothing_below() {
        let shown = working_tree("a\nb\n", Vec::new());

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![UNSTAGED, UNSTAGED]);
    }

    #[test]
    fn counts_a_last_line_without_a_newline() {
        let shown = working_tree("a\nb", vec![head("a\nb")]);

        let origins = line_origins(&shown, EXACT)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();

        assert_eq!(origins, vec![held_by_head(1), held_by_head(2)]);
    }

    mod during_a_merge {
        use super::*;

        #[test]
        fn holds_a_merged_in_line_by_the_merged_commit() {
            let merged = index(
                "a\ntheirs\nb\n",
                vec![head("a\nb\n"), merge_head("a\ntheirs\nb\n")],
            );
            let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

            let origins = line_origins(&shown, EXACT)
                .unwrap()
                .iter()
                .collect::<Vec<_>>();

            assert_eq!(
                origins,
                vec![held_by_head(1), held_by_merge_head(2), held_by_head(2)]
            );
        }

        #[test]
        fn holds_untouched_lines_between_both_sides_changes_by_head() {
            let ours = "1\nOURS\n3\n4\n5\n6\n";
            let theirs = "1\n2\n3\n4\nTHEIRS\n6\n";
            let both = "1\nOURS\n3\n4\nTHEIRS\n6\n";
            let merged = index(both, vec![head(ours), merge_head(theirs)]);
            let shown = working_tree(both, vec![merged]);

            let origins = line_origins(&shown, EXACT)
                .unwrap()
                .iter()
                .collect::<Vec<_>>();

            assert_eq!(
                origins,
                vec![
                    held_by_head(1),
                    held_by_head(2),
                    held_by_head(3),
                    held_by_head(4),
                    held_by_merge_head(5),
                    held_by_head(6),
                ]
            );
        }

        #[test]
        fn writes_a_line_neither_side_has_by_staged() {
            let merged = index(
                "a\nresolved\n",
                vec![head("a\nours\n"), merge_head("a\ntheirs\n")],
            );
            let shown = working_tree("a\nresolved\n", vec![merged]);

            let origins = line_origins(&shown, EXACT)
                .unwrap()
                .iter()
                .collect::<Vec<_>>();

            assert_eq!(origins, vec![held_by_head(1), STAGED]);
        }
    }

    mod when_whitespace_is_ignored {
        use super::*;

        #[test]
        fn holds_a_reindented_line() {
            let shown = working_tree("    a\nb\n", vec![head("a\nb\n")]);

            let origins = line_origins(&shown, IGNORING_WHITESPACE)
                .unwrap()
                .iter()
                .collect::<Vec<_>>();

            assert_eq!(origins, vec![held_by_head(1), held_by_head(2)]);
        }

        #[test]
        fn still_writes_a_reindented_line_when_whitespace_counts() {
            let shown = working_tree("    a\nb\n", vec![head("a\nb\n")]);

            let origins = line_origins(&shown, EXACT)
                .unwrap()
                .iter()
                .collect::<Vec<_>>();

            assert_eq!(origins, vec![UNSTAGED, held_by_head(2)]);
        }
    }
}
