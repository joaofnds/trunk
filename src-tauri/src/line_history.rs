//! The commits that changed a range of a file's lines, through the file's renames.
//!
//! The user's git reads them with `git log -L`, as it would in their terminal
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::Path;

use serde::Serialize;
use trunk_git::error::TrunkError;

use crate::boundary::Boundary;
use crate::file_history::{
    Change, CommitFields, FORMAT, FileChange, malformed, read_fields, run_log,
};
use crate::user_git::unquote;

/// The changes to ranges of one file's lines from a commit back, newest first, a
/// page at a time.
pub struct LineHistoryQuery<'a> {
    pub commit: git2::Oid,
    pub path: &'a [u8],
    /// The lines followed, numbered from 1, each range's last line part of it.
    pub ranges: &'a [RangeInclusive<u32>],
    /// How many of the newest changes an earlier page already showed.
    pub skip: u32,
    pub limit: u32,
}

/// Reads the history `query` asks for in the repository at `dir` with the user's git.
///
/// # Errors
///
/// Returns `file_history_error` with git's reason when git will not start or refuses,
/// as it does for a range past the file's end, `file_history_timeout` when git runs
/// past its deadline, and `file_history_output` when its output breaks the format
/// Trunk asked for. In a partial clone, returns what [`Boundary::refusal_of`] names.
pub async fn line_history(
    dir: &Path,
    query: &LineHistoryQuery<'_>,
) -> Result<LineHistory, TrunkError> {
    let path = trunk_git::staging::git_path(query.path)?;
    let boundary = Boundary::reading(dir, query.commit, query.path)?;
    let mut git = boundary.git();
    // A signature printed into the log, or paths without the a/ and b/ the user's
    // config can drop, would break the records Trunk reads.
    git.args(["-c", "log.showSignature=false"])
        .args(["log", "--no-color", "--encoding=UTF-8", "--no-textconv"])
        .args(["--src-prefix=a/", "--dst-prefix=b/"])
        .arg(format!("--format={FORMAT}%x00"))
        .arg(format!(
            "--max-count={}",
            u64::from(query.skip) + u64::from(query.limit) + 1
        ));
    for lines in query.ranges {
        let mut range = OsString::from(format!("-L{},{}:", lines.start(), lines.end()));
        range.push(path);
        git.arg(range);
    }
    git.arg(query.commit.to_string());

    let output = run_log(git, &boundary).await?;

    let skip = usize::try_from(query.skip).unwrap_or(usize::MAX);
    let limit = usize::try_from(query.limit).unwrap_or(usize::MAX);
    let mut changes: Vec<LineChange> = parse_line_log(&output, query.path)?
        .into_iter()
        .skip(skip)
        .collect();

    let more = changes.len() > limit;
    changes.truncate(limit);
    Ok(LineHistory { changes, more })
}

/// One page of a range's history.
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct LineHistory {
    pub changes: Vec<LineChange>,
    /// Older changes stand behind the last one, for a later page to read.
    pub more: bool,
}

/// One commit's change to the lines.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct LineChange {
    #[serde(flatten)]
    pub file: FileChange,
    /// The followed lines as the commit left them, a run for each range git followed,
    /// in the file's order. None for a merge that changed them while joining its
    /// parents, for which git prints no patch.
    pub ranges: Vec<LineRange>,
}

/// A run of the followed lines in the file a commit left.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct LineRange {
    /// The number of the run's first line, from 1.
    pub start: u32,
    pub lines: Vec<RangeLine>,
}

/// One followed line as a commit left it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct RangeLine {
    pub text: String,
    /// The commit wrote this line, where it left the others as they were.
    pub changed: bool,
}

/// Reads the records `git log -L` prints for [`FORMAT`] when the history starts at
/// `path`.
///
/// After its fields, each commit holds the patch git prints for the lines, or no
/// patch where a merge changed them while joining its parents. Such a merge keeps the
/// path the commit read before it held the lines under.
///
/// # Errors
///
/// Returns `file_history_output` when the output breaks that format.
pub fn parse_line_log(output: &[u8], path: &[u8]) -> Result<Vec<LineChange>, TrunkError> {
    let mut changes = Vec::new();
    let mut carried = path.to_vec();
    let mut rest = output;

    while !rest.is_empty() {
        let fields;
        (fields, rest) = read_fields(rest)?;
        let end = rest
            .windows(2)
            .position(|pair| pair == b"\n\x1e")
            .map_or(rest.len(), |at| at + 1);
        let body;
        (body, rest) = rest.split_at(end);

        let change = line_change(fields, &carried, Patch::parse(body)?)?;
        if let Some(earlier) = change.earlier_path {
            carried = earlier;
        }
        changes.push(change.change);
    }

    Ok(changes)
}

/// A commit's change to the lines, and the path the lines had before it where the
/// patch names one.
struct ReadChange {
    change: LineChange,
    earlier_path: Option<Vec<u8>>,
}

fn line_change(
    fields: CommitFields<'_>,
    carried: &[u8],
    patch: Option<Patch>,
) -> Result<ReadChange, TrunkError> {
    let Some(patch) = patch else {
        let file = FileChange::new(fields, carried, Change::Edited)?;
        return Ok(ReadChange {
            change: LineChange {
                file,
                ranges: Vec::new(),
            },
            earlier_path: None,
        });
    };

    let change = match &patch.old_path {
        None => Change::Added,
        Some(old) if *old == patch.new_path => Change::Edited,
        Some(old) => {
            let (old_path, old_path_bytes) = trunk_git::repository::display_git_path(old);
            Change::Renamed {
                old_path,
                old_path_bytes,
                edited: true,
            }
        }
    };
    let file = FileChange::new(fields, &patch.new_path, change)?;

    Ok(ReadChange {
        change: LineChange {
            file,
            ranges: patch.ranges,
        },
        earlier_path: patch.old_path,
    })
}

/// What a commit's patch for the lines says: the file's path before and after it, and
/// the lines as it left them.
struct Patch {
    /// None where the commit added the file.
    old_path: Option<Vec<u8>>,
    new_path: Vec<u8>,
    ranges: Vec<LineRange>,
}

impl Patch {
    /// The patch in `text`, which runs from the end of a commit's fields to the start
    /// of the next commit, or None where it holds none.
    ///
    /// Git's patch for the lines leaves out removed lines that lie past the range,
    /// so only what the commit left is read from it.
    fn parse(text: &[u8]) -> Result<Option<Self>, TrunkError> {
        let mut old_path = None;
        let mut new_path = None;
        let mut ranges: Vec<LineRange> = Vec::new();
        let mut counts = Vec::new();

        for line in text.split(|byte| *byte == b'\n') {
            if let Some(header) = line.strip_prefix(b"@@ ") {
                let (start, count) = new_side(header)?;
                ranges.push(LineRange {
                    start,
                    lines: Vec::new(),
                });
                counts.push(count);
                continue;
            }
            let Some(range) = ranges.last_mut() else {
                if let Some(field) = line.strip_prefix(b"--- ") {
                    old_path = Some(side_path(field, b"a/")?);
                } else if let Some(field) = line.strip_prefix(b"+++ ") {
                    new_path = Some(side_path(field, b"b/")?);
                }
                continue;
            };
            let (changed, text) = match line.split_first() {
                Some((b'+', text)) => (true, text),
                Some((b' ', text)) => (false, text),
                Some((b'-' | b'\\', _)) | None => continue,
                Some(_) => return Err(malformed("a patch holds a line outside its hunks")),
            };
            range.lines.push(RangeLine {
                text: String::from_utf8_lossy(text).into_owned(),
                changed,
            });
        }

        if ranges
            .iter()
            .zip(&counts)
            .any(|(range, count)| range.lines.len() != *count)
        {
            return Err(malformed(
                "a hunk holds more or fewer lines than its header counts",
            ));
        }
        match (old_path, new_path) {
            (None, None) => Ok(None),
            (Some(old_path), Some(Some(new_path))) => Ok(Some(Self {
                old_path,
                new_path,
                ranges,
            })),
            _ => Err(malformed(
                "a commit's patch does not name the file on both sides",
            )),
        }
    }
}

/// The first line and the count a hunk header gives for the file after the commit,
/// from the header past its opening `@@ `.
fn new_side(header: &[u8]) -> Result<(u32, usize), TrunkError> {
    let broken = || malformed("a hunk header does not say where its lines stand");
    let side = header
        .split(|byte| *byte == b' ')
        .find_map(|part| part.strip_prefix(b"+"))
        .ok_or_else(broken)?;
    let side = std::str::from_utf8(side).map_err(|_| broken())?;
    let (start, count) = side.split_once(',').unwrap_or((side, "1"));

    Ok((
        start.parse().map_err(|_| broken())?,
        count.parse().map_err(|_| broken())?,
    ))
}

/// The path one side of a patch names after its `prefix`, or None for `/dev/null`.
///
/// Git ends a path holding a space with a tab, and quotes one holding a byte that needs
/// an escape, prefix and all.
fn side_path(field: &[u8], prefix: &[u8]) -> Result<Option<Vec<u8>>, TrunkError> {
    if field == b"/dev/null" {
        return Ok(None);
    }

    let field = field.strip_suffix(b"\t").unwrap_or(field);
    let named = unquote(field).map_err(malformed)?;
    let path = named
        .strip_prefix(prefix)
        .ok_or_else(|| malformed("a patch names a path without its side's prefix"))?;

    Ok(Some(path.to_vec()))
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::file_history::Change;
    use git2::{Repository, Signature, Time};
    #[cfg(unix)]
    use trunk_git::test_repo::signed_head_shown_in_log;
    use trunk_git::test_repo::{commit_files_as, fixture, head_commit};

    fn by(name: &str, seconds: i64) -> Signature<'static> {
        Signature::new(
            name,
            &format!("{name}@example.invalid"),
            &Time::new(seconds, 0),
        )
        .unwrap()
    }

    /// The history of `first..=last` of `path` from HEAD of the repository in `dir`,
    /// opened here so the future holds no borrowed repository across the wait.
    async fn history_at_head(dir: &Path, path: &str, first: u32, last: u32) -> LineHistory {
        history_at_head_result(dir, path, first, last)
            .await
            .unwrap()
    }

    /// The history [`history_at_head`] reads, or git's refusal of it.
    async fn history_at_head_result(
        dir: &Path,
        path: &str,
        first: u32,
        last: u32,
    ) -> Result<LineHistory, TrunkError> {
        let lines = first..=last;
        let query = LineHistoryQuery {
            commit: head_commit(&Repository::open(dir).unwrap()),
            path: path.as_bytes(),
            ranges: std::slice::from_ref(&lines),
            skip: 0,
            limit: 50,
        };

        line_history(dir, &query).await
    }

    fn events(history: &LineHistory) -> Vec<(&str, &str, &Change)> {
        history
            .changes
            .iter()
            .map(|change| {
                (
                    change.file.author_name.as_str(),
                    change.file.summary.as_str(),
                    &change.file.change,
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn the_commits_that_changed_the_lines_come_newest_first() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("base\nmax\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("other.ts", Some("x\n"))],
            &by("Ana", 150),
            "Elsewhere",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("BASE\nmax\n"))],
            &by("Leo", 200),
            "Another line",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("BASE\nMAX\n"))],
            &by("Adam", 300),
            "Wait longer",
        );

        let history = history_at_head(dir.path(), "retry.ts", 2, 2).await;

        assert_eq!(
            events(&history),
            [
                ("Adam", "Wait longer", &Change::Edited),
                ("Mia", "Retry", &Change::Added),
            ]
        );
        assert!(!history.more);
    }

    #[tokio::test]
    async fn a_change_holds_the_lines_as_it_left_them_with_the_ones_it_wrote_marked() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("base\nmax\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("base\nMAX\n"))],
            &by("Adam", 200),
            "Wait longer",
        );

        let history = history_at_head(dir.path(), "retry.ts", 1, 2).await;

        assert_eq!(
            history.changes[0].ranges,
            [LineRange {
                start: 1,
                lines: vec![
                    RangeLine {
                        text: "base".to_owned(),
                        changed: false,
                    },
                    RangeLine {
                        text: "MAX".to_owned(),
                        changed: true,
                    },
                ],
            }]
        );
    }

    fn paths(history: &LineHistory) -> Vec<&str> {
        history
            .changes
            .iter()
            .map(|change| change.file.path.as_str())
            .collect()
    }

    const SIX: &str = "one\ntwo\nthree\nfour\nfive\nsix\n";

    #[tokio::test]
    async fn the_changes_before_a_rename_stand_under_the_old_path_and_the_rename_is_not_one() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("backoff.ts", Some(SIX))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("backoff.ts", None), ("retry.ts", Some(SIX))],
            &by("Leo", 200),
            "Move it",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("one\ntwo\nthree\nfour\nfive\nSIX\n"))],
            &by("Adam", 300),
            "Shout",
        );

        let history = history_at_head(dir.path(), "retry.ts", 6, 6).await;

        assert_eq!(paths(&history), ["retry.ts", "backoff.ts"]);
    }

    #[tokio::test]
    async fn a_rename_that_also_changed_the_lines_names_the_old_path() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("backoff.ts", Some(SIX))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[
                ("backoff.ts", None),
                ("retry.ts", Some("one\ntwo\nthree\nfour\nfive\nSIX\n")),
            ],
            &by("Leo", 200),
            "Move and shout",
        );

        let history = history_at_head(dir.path(), "retry.ts", 6, 6).await;

        assert_eq!(
            events(&history)[0],
            (
                "Leo",
                "Move and shout",
                &Change::Renamed {
                    old_path: "backoff.ts".to_owned(),
                    old_path_bytes: None,
                    edited: true,
                }
            )
        );
    }

    #[tokio::test]
    async fn a_page_stops_at_its_limit_and_the_next_page_counts_only_changes_to_the_lines() {
        let (dir, repo) = fixture();
        for (n, text) in ["1\nx\n", "2\nx\n", "2\ny\n", "3\ny\n", "4\ny\n"]
            .into_iter()
            .enumerate()
        {
            commit_files_as(
                &repo,
                &[("retry.ts", Some(text))],
                &by("Mia", 100 + i64::try_from(n).unwrap()),
                text.lines().next().unwrap(),
            );
        }
        let page = |skip| LineHistoryQuery {
            commit: head_commit(&repo),
            path: b"retry.ts",
            ranges: std::slice::from_ref(&(1..=1)),
            skip,
            limit: 2,
        };

        let first = line_history(dir.path(), &page(0)).await.unwrap();
        let second = line_history(dir.path(), &page(2)).await.unwrap();

        let summaries = |history: &LineHistory| -> Vec<String> {
            history
                .changes
                .iter()
                .map(|c| c.file.summary.clone())
                .collect()
        };
        assert_eq!(
            (summaries(&first), first.more),
            (vec!["4".to_owned(), "3".to_owned()], true)
        );
        assert_eq!(
            (summaries(&second), second.more),
            (vec!["2".to_owned(), "1".to_owned()], false)
        );
    }

    #[tokio::test]
    async fn a_user_who_drops_the_side_prefixes_from_patches_still_gets_the_paths() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        repo.config()
            .unwrap()
            .set_bool("diff.noprefix", true)
            .unwrap();

        let history = history_at_head(dir.path(), "retry.ts", 1, 1).await;

        assert_eq!(paths(&history), ["retry.ts"]);
    }

    #[tokio::test]
    async fn a_path_holding_a_space_reads_back_whole() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("my retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );

        let history = history_at_head(dir.path(), "my retry.ts", 1, 1).await;

        assert_eq!(paths(&history), ["my retry.ts"]);
    }

    #[tokio::test]
    async fn a_path_git_quotes_reads_back_as_the_name_it_holds() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("we\"ird.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );

        let history = history_at_head(dir.path(), "we\"ird.ts", 1, 1).await;

        assert_eq!(paths(&history), ["we\"ird.ts"]);
    }

    #[tokio::test]
    async fn lines_past_the_end_of_the_file_are_refused_with_gits_reason() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        let query = LineHistoryQuery {
            commit: head_commit(&repo),
            path: b"retry.ts",
            ranges: std::slice::from_ref(&(5..=6)),
            skip: 0,
            limit: 50,
        };

        let error = line_history(dir.path(), &query).await.unwrap_err();

        assert_eq!(error.code, "file_history_error");
    }

    #[tokio::test]
    async fn several_ranges_are_followed_in_one_history() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\nc\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("A\nb\nc\n"))],
            &by("Leo", 200),
            "Shout the first",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("A\nB\nc\n"))],
            &by("Ana", 300),
            "Shout the second",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("A\nB\nC\n"))],
            &by("Ivo", 400),
            "Shout the third",
        );
        let query = LineHistoryQuery {
            commit: head_commit(&repo),
            path: b"retry.ts",
            ranges: &[1..=1, 3..=3],
            skip: 0,
            limit: 50,
        };

        let history = line_history(dir.path(), &query).await.unwrap();

        let summaries: Vec<&str> = history
            .changes
            .iter()
            .map(|change| change.file.summary.as_str())
            .collect();
        assert_eq!(summaries, ["Shout the third", "Shout the first", "Retry"]);
        let starts: Vec<u32> = history.changes[2]
            .ranges
            .iter()
            .map(|range| range.start)
            .collect();
        assert_eq!(starts, [1, 3]);
    }

    #[tokio::test]
    async fn reads_the_text_as_stored_where_a_replace_ref_stands_in_for_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\n"))],
            &by("Mia", 100),
            "Retry",
        );
        let stored = repo
            .find_commit(head_commit(&repo))
            .unwrap()
            .tree()
            .unwrap()
            .get_path(Path::new("retry.ts"))
            .unwrap()
            .id();
        let stand_in = repo.blob(b"x\ny\nz\n").unwrap();
        repo.reference(
            &format!("refs/replace/{stored}"),
            stand_in,
            false,
            "replace",
        )
        .unwrap();
        let query = LineHistoryQuery {
            commit: head_commit(&repo),
            path: b"retry.ts",
            ranges: std::slice::from_ref(&(3..=3)),
            skip: 0,
            limit: 50,
        };

        // The stand-in has a third line, the stored text does not.
        let error = line_history(dir.path(), &query).await.unwrap_err();

        assert!(error.message.contains("only 2 lines"), "{}", error.message);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn reads_the_text_as_stored_where_a_textconv_would_rewrite_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[
                (".gitattributes", Some("*.ts diff=twice\n")),
                ("retry.ts", Some("a\nb\n")),
            ],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nB\n"))],
            &by("Leo", 200),
            "Shout",
        );
        repo.config()
            .unwrap()
            .set_str("diff.twice.textconv", "sed p")
            .unwrap();

        // The textconv prints each line twice, so its patch numbers other lines.
        let history = history_at_head(dir.path(), "retry.ts", 1, 2).await;

        let lines: Vec<(&str, bool)> = history.changes[0].ranges[0]
            .lines
            .iter()
            .map(|line| (line.text.as_str(), line.changed))
            .collect();
        assert_eq!(lines, [("a", false), ("B", true)]);
    }

    #[tokio::test]
    async fn a_partial_clone_reads_no_history_it_would_have_to_fetch() {
        let (source, source_repo) = fixture();
        commit_files_as(
            &source_repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &source_repo,
            &[("retry.ts", Some("a\nb\n"))],
            &by("Leo", 200),
            "Wait",
        );
        let clone = tempfile::tempdir().unwrap();
        crate::boundary::testing::blobless_clone(source.path(), clone.path());
        // The checkout fetched HEAD's file, so only the older text is missing.
        let blob = crate::boundary::testing::missing_blob(clone.path(), "HEAD~1", "retry.ts");

        let error = history_at_head_result(clone.path(), "retry.ts", 1, 1)
            .await
            .unwrap_err();

        assert_eq!(error.code, "not_downloaded", "{}", error.message);
        let repo = Repository::open(clone.path()).unwrap();
        assert!(!repo.odb().unwrap().exists(blob));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_user_who_shows_signatures_in_their_log_still_gets_the_history() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(&repo, &[("retry.ts", Some("b\n"))], &by("Leo", 200), "Wait");
        let query = LineHistoryQuery {
            commit: signed_head_shown_in_log(&repo),
            path: b"retry.ts",
            ranges: std::slice::from_ref(&(1..=1)),
            skip: 0,
            limit: 50,
        };

        let history = line_history(dir.path(), &query).await.unwrap();

        assert_eq!(
            events(&history),
            [
                ("Leo", "Wait", &Change::Edited),
                ("Mia", "Retry", &Change::Added),
            ]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEO: &str = "1111111111111111111111111111111111111111";
    const MIA: &str = "2222222222222222222222222222222222222222";

    fn record(commit: &str, patch: &str) -> String {
        format!(
            "\x1e{commit}\0\0Leo\0leo@example.invalid\x00200\0Ci\0ci@example.invalid\x00300\0Wait\0\n{patch}"
        )
    }

    const EDIT: &str = "\ndiff --git a/retry.ts b/retry.ts\nindex 1..2 100644\n--- a/retry.ts\n+++ b/retry.ts\n@@ -2,1 +2,1 @@ fn\n-max\n+MAX\n";

    #[test]
    fn a_merge_that_changed_the_lines_while_joining_keeps_the_path_read_before_it() {
        let rename = "\ndiff --git a/old.ts b/retry.ts\nindex 1..2 100644\n--- a/old.ts\n+++ b/retry.ts\n@@ -2,1 +2,1 @@\n-max\n+MAX\n";
        let output = record(LEO, rename) + &record(MIA, "");

        let changes = parse_line_log(output.as_bytes(), b"retry.ts").unwrap();

        let merge = &changes[1];
        assert_eq!(
            (
                merge.file.path.as_str(),
                &merge.file.change,
                merge.ranges.len()
            ),
            ("old.ts", &Change::Edited, 0)
        );
    }

    #[test]
    fn a_hunk_line_git_does_not_print_is_refused() {
        let output = record(LEO, &EDIT.replace("+MAX\n", "+MAX\n?MAX\n"));

        let error = parse_line_log(output.as_bytes(), b"retry.ts").unwrap_err();

        assert_eq!(error.code, "file_history_output");
    }

    #[test]
    fn a_hunk_header_that_leaves_out_a_count_of_one_reads_one_line() {
        let output = record(LEO, &EDIT.replace("@@ -2,1 +2,1 @@", "@@ -2 +2 @@"));

        let changes = parse_line_log(output.as_bytes(), b"retry.ts").unwrap();

        assert_eq!(
            changes[0].ranges,
            [LineRange {
                start: 2,
                lines: vec![RangeLine {
                    text: "MAX".to_owned(),
                    changed: true,
                }],
            }]
        );
    }

    #[test]
    fn a_hunk_shorter_than_its_header_counts_is_refused() {
        let output = record(LEO, &EDIT.replace("+2,1", "+2,2"));

        let error = parse_line_log(output.as_bytes(), b"retry.ts").unwrap_err();

        assert_eq!(error.code, "file_history_output");
    }

    #[test]
    fn a_patch_naming_only_one_side_is_refused() {
        let output = record(LEO, &EDIT.replace("--- a/retry.ts\n", ""));

        let error = parse_line_log(output.as_bytes(), b"retry.ts").unwrap_err();

        assert_eq!(error.code, "file_history_output");
    }
}
