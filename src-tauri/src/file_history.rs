//! A file's history read from the user's git, following the file through its renames
//! as `git log --follow` does in their terminal
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use trunk_git::error::TrunkError;
use trunk_git::repository::display_git_path;

use crate::boundary::Boundary;
use crate::user_git::UserGit;

/// The changes to one file from a commit back, newest first, a page at a time.
pub struct FileHistoryQuery<'a> {
    pub commit: git2::Oid,
    pub path: &'a [u8],
    /// The oldest commit to read back to, or none to read to the file's first.
    pub since: Option<git2::Oid>,
    /// How many of the newest changes an earlier page already showed.
    pub skip: u32,
    pub limit: u32,
}

/// Reads the history `query` asks for in the repository at `dir` with the user's git.
///
/// # Errors
///
/// Returns `file_history_error` with git's reason when git will not start or refuses,
/// `file_history_timeout` when git runs past its deadline, and `file_history_output`
/// when its output breaks the format Trunk asked for. In a partial clone, returns
/// what [`Boundary::refusal_of`] names.
pub async fn file_history(
    dir: &Path,
    query: &FileHistoryQuery<'_>,
) -> Result<FileHistory, TrunkError> {
    let path = trunk_git::staging::git_path(query.path)?;
    let boundary = Boundary::reading(dir, query.commit, query.path)?;
    let mut git = boundary.git();
    // A signature printed into the log, or a first commit shown without its change,
    // would break the records Trunk reads.
    git.args(["-c", "log.showSignature=false"])
        .args(["-c", "log.showRoot=true"])
        .args(["log", "--follow"])
        .args([
            "--raw",
            "--no-abbrev",
            "-z",
            "--no-color",
            "--encoding=UTF-8",
        ])
        .arg(format!("--format={FORMAT}"))
        // `--skip` under `--follow` also counts the commits it walks and does not
        // show, so the earlier pages are read again and dropped here.
        .arg(format!(
            "--max-count={}",
            u64::from(query.skip) + u64::from(query.limit) + 1
        ))
        .arg(query.commit.to_string())
        .args(query.since.map(|oldest| format!("^{oldest}^@")))
        .arg("--")
        .arg(path);

    let output = run_log(git, &boundary).await?;

    let skip = usize::try_from(query.skip).unwrap_or(usize::MAX);
    let limit = usize::try_from(query.limit).unwrap_or(usize::MAX);
    let mut changes: Vec<FileChange> = parse_log(&output)?.into_iter().skip(skip).collect();

    let more = changes.len() > limit;
    changes.truncate(limit);
    Ok(FileHistory { changes, more })
}

/// What `git` printed, once it exits within its deadline.
///
/// # Errors
///
/// Returns `file_history_error` with git's reason when git will not start or refuses,
/// `needs_newer_git` when `boundary` is a partial clone's and git cannot run without
/// fetching, `not_downloaded` when it needed an object the clone has not fetched, and
/// `file_history_timeout` when git runs past its deadline.
pub async fn run_log(git: UserGit, boundary: &Boundary) -> Result<Vec<u8>, TrunkError> {
    let output = git
        .spawn()
        .map_err(|e| TrunkError::new("file_history_error", e.to_string()))?
        .wait_bounded(DEADLINE)
        .await
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::TimedOut => TrunkError::new(
                "file_history_timeout",
                format!(
                    "git log ran past {} seconds and was stopped.",
                    DEADLINE.as_secs()
                ),
            ),
            _ => TrunkError::new("file_history_error", e.to_string()),
        })?;
    if !output.status.success() {
        return Err(boundary.refusal_of(&output, "file_history_error"));
    }

    Ok(output.stdout)
}

const DEADLINE: Duration = Duration::from_secs(10);

/// Each commit opens with a record separator and lists its fields apart by NULs, so
/// no name or subject can be read as the start of the next. [`read_fields`] reads
/// them back.
pub const FORMAT: &str = "%x1e%H%x00%P%x00%aN%x00%aE%x00%at%x00%cN%x00%cE%x00%ct%x00%s";

/// The fields [`FORMAT`] prints for one commit, in its order.
pub type CommitFields<'a> = [&'a [u8]; 9];

/// The fields of the commit `record` starts with, after its record separator, and
/// what follows them.
///
/// # Errors
///
/// Returns `file_history_output` when `record` does not start a commit or a field
/// has no end.
pub fn read_fields(record: &[u8]) -> Result<(CommitFields<'_>, &[u8]), TrunkError> {
    let mut rest = record
        .strip_prefix(b"\x1e")
        .ok_or_else(|| malformed("a commit does not start where the last one ended"))?;
    let mut fields: CommitFields<'_> = [&[]; 9];
    for field in &mut fields {
        (*field, rest) = until_nul(rest)?;
    }

    Ok((fields, rest))
}

/// One page of a file's history.
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct FileHistory {
    pub changes: Vec<FileChange>,
    /// Older changes stand behind the last one, for a later page to read.
    pub more: bool,
}

/// One commit's change to the file.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct FileChange {
    pub commit: String,
    pub parents: Vec<String>,
    pub summary: String,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_timestamp: i64,
    /// The file's path after the change, or the path a deletion removed.
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(flatten)]
    pub change: Change,
}

/// What the commit did to the file.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Added,
    Edited,
    /// Only the file's mode changed, as when it was made executable.
    ModeChanged,
    Deleted,
    /// The file moved here from `old_path`, and `edited` says whether its text changed
    /// in the same commit.
    Renamed {
        old_path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        old_path_bytes: Option<Vec<u8>>,
        edited: bool,
    },
    /// The file began as a copy of `old_path`, which stayed where it was.
    Copied {
        old_path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        old_path_bytes: Option<Vec<u8>>,
        edited: bool,
    },
    /// The file became a symlink or a submodule, or stopped being one.
    TypeChanged,
}

/// Reads the records `git log --raw -z` prints for [`FORMAT`].
///
/// After its fields and git's NUL, each commit holds one line of `--raw` output for the
/// followed file: its modes, blobs and status, then the path, or the old and new
/// paths of a rename or copy, each ended by a NUL.
///
/// # Errors
///
/// Returns `file_history_output` when the output breaks that format.
pub fn parse_log(output: &[u8]) -> Result<Vec<FileChange>, TrunkError> {
    let mut changes = Vec::new();
    let mut rest = output;

    while !rest.is_empty() {
        let fields;
        (fields, rest) = read_fields(rest)?;
        rest = rest
            .strip_prefix(b"\n:")
            .ok_or_else(|| malformed("a commit names no change to the file"))?;
        let (raw, after) = until_nul(rest)?;
        let (path, after) = until_nul(after)?;
        rest = after;

        let raw = Raw::parse(raw)?;
        let old_path = if matches!(raw.status, b'R' | b'C') {
            let (new_path, after) = until_nul(rest)?;
            rest = after;
            Some((path, new_path))
        } else {
            None
        };
        let (path, change) = change(&raw, path, old_path)?;
        changes.push(FileChange::new(fields, path, change)?);
    }

    Ok(changes)
}

fn until_nul(bytes: &[u8]) -> Result<(&[u8], &[u8]), TrunkError> {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| malformed("a field has no end"))?;
    Ok((&bytes[..end], &bytes[end + 1..]))
}

/// The `--raw` line before the paths: the file's mode and blob on each side, and what
/// the commit did to it.
struct Raw<'a> {
    old_blob: &'a [u8],
    new_blob: &'a [u8],
    status: u8,
}

impl<'a> Raw<'a> {
    fn parse(line: &'a [u8]) -> Result<Self, TrunkError> {
        let parts: Vec<&[u8]> = line.split(|byte| *byte == b' ').collect();
        let [_old_mode, _new_mode, old_blob, new_blob, status] = parts[..] else {
            return Err(malformed("a change line does not hold five parts"));
        };
        let status = *status
            .first()
            .ok_or_else(|| malformed("a change line names no status"))?;

        Ok(Self {
            old_blob,
            new_blob,
            status,
        })
    }

    fn edited(&self) -> bool {
        self.old_blob != self.new_blob
    }
}

/// What the `--raw` line says the commit did, and the file's path after it.
fn change<'a>(
    raw: &Raw<'_>,
    path: &'a [u8],
    renamed: Option<(&'a [u8], &'a [u8])>,
) -> Result<(&'a [u8], Change), TrunkError> {
    let (path, change) = match (raw.status, renamed) {
        (b'A', None) => (path, Change::Added),
        (b'M', None) if raw.edited() => (path, Change::Edited),
        (b'M', None) => (path, Change::ModeChanged),
        (b'D', None) => (path, Change::Deleted),
        (b'T', None) => (path, Change::TypeChanged),
        (b'R', Some((old, new))) => {
            let (old_path, old_path_bytes) = display_git_path(old);
            let edited = raw.edited();
            (
                new,
                Change::Renamed {
                    old_path,
                    old_path_bytes,
                    edited,
                },
            )
        }
        (b'C', Some((old, new))) => {
            let (old_path, old_path_bytes) = display_git_path(old);
            let edited = raw.edited();
            (
                new,
                Change::Copied {
                    old_path,
                    old_path_bytes,
                    edited,
                },
            )
        }
        (status, _) => {
            return Err(malformed(&format!(
                "a change has the unknown status {}",
                char::from(status)
            )));
        }
    };

    Ok((path, change))
}

impl FileChange {
    /// The change a commit made to the file at `path`, from the commit's fields as
    /// [`FORMAT`] printed them.
    ///
    /// # Errors
    ///
    /// Returns `file_history_output` when a time is not a number.
    pub fn new(
        [
            commit,
            parents,
            author_name,
            author_email,
            author_time,
            committer_name,
            committer_email,
            committer_time,
            summary,
        ]: CommitFields<'_>,
        path: &[u8],
        change: Change,
    ) -> Result<Self, TrunkError> {
        let text = |field: &[u8]| String::from_utf8_lossy(field).into_owned();
        let (path, path_bytes) = display_git_path(path);

        Ok(Self {
            commit: text(commit),
            parents: parents
                .split(|byte| *byte == b' ')
                .filter(|parent| !parent.is_empty())
                .map(text)
                .collect(),
            summary: text(summary),
            author_name: text(author_name),
            author_email: text(author_email),
            author_timestamp: timestamp(author_time)?,
            committer_name: text(committer_name),
            committer_email: text(committer_email),
            committer_timestamp: timestamp(committer_time)?,
            path,
            path_bytes,
            change,
        })
    }
}

fn timestamp(field: &[u8]) -> Result<i64, TrunkError> {
    std::str::from_utf8(field)
        .ok()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| {
            malformed(&format!(
                "a time is not a number: {}",
                String::from_utf8_lossy(field)
            ))
        })
}

/// The error for `git log` output that breaks the format Trunk asked for, saying
/// `what` broke it.
#[must_use]
pub fn malformed(what: &str) -> TrunkError {
    TrunkError::new(
        "file_history_output",
        format!("git log printed output Trunk cannot read: {what}."),
    )
}

#[cfg(test)]
mod engine_tests {
    use std::fmt::Write as _;

    use super::*;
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

    /// The history of `path` from HEAD of the repository in `dir`, opened here so the
    /// future holds no borrowed repository across the wait.
    async fn history_at_head(dir: &Path, path: &str) -> FileHistory {
        let query = FileHistoryQuery {
            commit: head_commit(&Repository::open(dir).unwrap()),
            path: path.as_bytes(),
            since: None,
            skip: 0,
            limit: 50,
        };

        file_history(dir, &query).await.unwrap()
    }

    /// The history of `path` from HEAD of the repository in `dir`, or git's refusal.
    async fn history_result(dir: &Path, path: &str) -> Result<FileHistory, TrunkError> {
        let query = FileHistoryQuery {
            commit: head_commit(&Repository::open(dir).unwrap()),
            path: path.as_bytes(),
            since: None,
            skip: 0,
            limit: 50,
        };

        file_history(dir, &query).await
    }

    #[tokio::test]
    async fn reads_each_commit_as_stored_where_a_replace_ref_stands_in_for_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        let stored = repo.find_commit(head_commit(&repo)).unwrap();
        let stand_in = repo
            .commit(
                None,
                &stored.author(),
                &stored.committer(),
                "Stand in",
                &stored.tree().unwrap(),
                &[],
            )
            .unwrap();
        repo.reference(
            &format!("refs/replace/{}", stored.id()),
            stand_in,
            false,
            "replace",
        )
        .unwrap();

        let history = history_at_head(dir.path(), "retry.ts").await;

        let summaries: Vec<&str> = history
            .changes
            .iter()
            .map(|change| change.summary.as_str())
            .collect();
        assert_eq!(summaries, ["Retry"]);
    }

    #[tokio::test]
    async fn a_partial_clone_says_it_lacks_what_a_rename_needs_and_fetches_nothing() {
        let (source, source_repo) = fixture();
        let text: String = (1..=20).fold(String::new(), |mut text, n| {
            writeln!(text, "line {n}").unwrap();
            text
        });
        commit_files_as(
            &source_repo,
            &[("retry.ts", Some(&text))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &source_repo,
            &[
                ("retry.ts", None),
                ("wait.ts", Some(&format!("{text}line 21\n"))),
            ],
            &by("Leo", 200),
            "Rename",
        );
        let clone = tempfile::tempdir().unwrap();
        crate::boundary::testing::blobless_clone(source.path(), clone.path());
        // The checkout fetched the file as it stands, so only the renamed-from text
        // is missing, which git names while comparing the two.
        let older = crate::boundary::testing::missing_blob(clone.path(), "HEAD~1", "retry.ts");
        let repo = Repository::open(clone.path()).unwrap();

        let error = history_result(clone.path(), "wait.ts").await.unwrap_err();

        assert_eq!(error.code, "not_downloaded");
        assert!(!repo.odb().unwrap().exists(older));
    }

    fn events(history: &FileHistory) -> Vec<(&str, &str, &Change)> {
        history
            .changes
            .iter()
            .map(|change| {
                (
                    change.author_name.as_str(),
                    change.summary.as_str(),
                    &change.change,
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn the_commits_that_changed_the_file_come_newest_first() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("other.ts", Some("x\n"))],
            &by("Ana", 150),
            "Elsewhere",
        );
        commit_files_as(&repo, &[("retry.ts", Some("b\n"))], &by("Leo", 200), "Wait");

        let history = history_at_head(dir.path(), "retry.ts").await;

        assert_eq!(
            events(&history),
            [
                ("Leo", "Wait", &Change::Edited),
                ("Mia", "Retry", &Change::Added),
            ]
        );
        assert!(!history.more);
    }

    #[tokio::test]
    async fn a_rename_is_its_own_event_and_the_history_goes_on_under_the_old_name() {
        let (dir, repo) = fixture();
        let text = "one\ntwo\nthree\nfour\nfive\nsix\n";
        commit_files_as(&repo, &[("retry.ts", Some(text))], &by("Mia", 100), "Retry");
        commit_files_as(
            &repo,
            &[("retry.ts", None), ("backoff.ts", Some(text))],
            &by("Leo", 200),
            "Rename",
        );

        let history = history_at_head(dir.path(), "backoff.ts").await;

        assert_eq!(
            events(&history),
            [
                (
                    "Leo",
                    "Rename",
                    &Change::Renamed {
                        old_path: "retry.ts".to_owned(),
                        old_path_bytes: None,
                        edited: false,
                    }
                ),
                ("Mia", "Retry", &Change::Added),
            ]
        );
        let paths: Vec<&str> = history.changes.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(paths, ["backoff.ts", "retry.ts"]);
    }

    #[tokio::test]
    async fn a_rename_that_also_changed_the_text_says_so() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("one\ntwo\nthree\nfour\nfive\nsix\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[
                ("retry.ts", None),
                ("backoff.ts", Some("one\ntwo\nthree\nfour\nfive\nSIX\n")),
            ],
            &by("Leo", 200),
            "Rename",
        );

        let history = history_at_head(dir.path(), "backoff.ts").await;

        assert!(matches!(
            history.changes[0].change,
            Change::Renamed { edited: true, .. }
        ));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_commit_that_changed_only_the_mode_reads_as_a_mode_change() {
        use std::os::unix::fs::PermissionsExt as _;

        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("run.sh", Some("echo\n"))],
            &by("Mia", 100),
            "Script",
        );
        let script = dir.path().join("run.sh");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        commit_files_as(
            &repo,
            &[("run.sh", Some("echo\n"))],
            &by("Leo", 200),
            "Make it runnable",
        );

        let history = history_at_head(dir.path(), "run.sh").await;

        assert_eq!(history.changes[0].change, Change::ModeChanged);
    }

    #[tokio::test]
    async fn a_file_the_shown_commit_deleted_starts_with_its_deletion() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(&repo, &[("retry.ts", None)], &by("Leo", 200), "Drop it");

        let history = history_at_head(dir.path(), "retry.ts").await;

        assert_eq!(
            events(&history),
            [
                ("Leo", "Drop it", &Change::Deleted),
                ("Mia", "Retry", &Change::Added),
            ]
        );
    }

    #[tokio::test]
    async fn commits_newer_than_the_shown_one_are_left_out() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        let shown = head_commit(&repo);
        commit_files_as(&repo, &[("retry.ts", Some("b\n"))], &by("Leo", 200), "Wait");
        let query = FileHistoryQuery {
            commit: shown,
            path: b"retry.ts",
            since: None,
            skip: 0,
            limit: 50,
        };

        let history = file_history(dir.path(), &query).await.unwrap();

        assert_eq!(events(&history), [("Mia", "Retry", &Change::Added)]);
    }

    #[tokio::test]
    async fn a_page_stops_at_its_limit_and_the_next_page_goes_on_from_there() {
        let (dir, repo) = fixture();
        for (n, summary) in ["One", "Two", "Three", "Four"].into_iter().enumerate() {
            commit_files_as(
                &repo,
                &[("retry.ts", Some(summary))],
                &by("Mia", 100 + i64::try_from(n).unwrap()),
                summary,
            );
        }
        let page = |skip| FileHistoryQuery {
            commit: head_commit(&repo),
            path: b"retry.ts",
            since: None,
            skip,
            limit: 2,
        };

        let first = file_history(dir.path(), &page(0)).await.unwrap();
        let second = file_history(dir.path(), &page(2)).await.unwrap();

        let summaries = |history: &FileHistory| -> Vec<String> {
            history.changes.iter().map(|c| c.summary.clone()).collect()
        };
        assert_eq!(
            (summaries(&first), first.more),
            (vec!["Four".to_owned(), "Three".to_owned()], true)
        );
        assert_eq!(
            (summaries(&second), second.more),
            (vec!["Two".to_owned(), "One".to_owned()], false)
        );
    }

    #[tokio::test]
    async fn the_next_page_counts_only_the_commits_that_changed_the_file() {
        let (dir, repo) = fixture();
        commit_files_as(&repo, &[("retry.ts", Some("1"))], &by("Mia", 100), "One");
        commit_files_as(&repo, &[("retry.ts", Some("2"))], &by("Mia", 200), "Two");
        commit_files_as(
            &repo,
            &[("other.ts", Some("x"))],
            &by("Ana", 300),
            "Elsewhere",
        );
        commit_files_as(&repo, &[("retry.ts", Some("3"))], &by("Mia", 400), "Three");
        let second_page = FileHistoryQuery {
            commit: head_commit(&repo),
            path: b"retry.ts",
            since: None,
            skip: 2,
            limit: 2,
        };

        let history = file_history(dir.path(), &second_page).await.unwrap();

        assert_eq!(events(&history), [("Mia", "One", &Change::Added)]);
    }

    #[tokio::test]
    async fn the_commit_that_added_the_file_is_listed_where_the_user_hides_first_commits() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        repo.config()
            .unwrap()
            .set_bool("log.showRoot", false)
            .unwrap();

        let history = history_at_head(dir.path(), "retry.ts").await;

        assert_eq!(events(&history), [("Mia", "Retry", &Change::Added)]);
    }

    #[tokio::test]
    async fn a_path_holding_glob_characters_names_only_that_file() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("a[1].ts", Some("a\n"))],
            &by("Mia", 100),
            "Bracketed",
        );
        commit_files_as(&repo, &[("a1.ts", Some("b\n"))], &by("Leo", 200), "Plain");

        let history = history_at_head(dir.path(), "a[1].ts").await;

        assert_eq!(events(&history), [("Mia", "Bracketed", &Change::Added)]);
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
        let signed = signed_head_shown_in_log(&repo);
        let query = FileHistoryQuery {
            commit: signed,
            path: b"retry.ts",
            since: None,
            skip: 0,
            limit: 50,
        };

        let history = file_history(dir.path(), &query).await.unwrap();

        assert_eq!(
            events(&history),
            [
                ("Leo", "Wait", &Change::Edited),
                ("Mia", "Retry", &Change::Added),
            ]
        );
    }

    #[tokio::test]
    async fn a_path_no_commit_ever_held_has_no_history() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );

        let history = history_at_head(dir.path(), "never.ts").await;

        assert_eq!(history, FileHistory::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEO: &str = "1111111111111111111111111111111111111111";
    const BLOB_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const BLOB_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn record(raw: &str, paths: &[&[u8]]) -> Vec<u8> {
        let mut out = format!(
            "\x1e{LEO}\0\0Leo\0leo@example.invalid\x00200\0Ci\0ci@example.invalid\x00300\0Wait\0\n:{raw}\0"
        )
        .into_bytes();
        for path in paths {
            out.extend_from_slice(path);
            out.push(0);
        }
        out
    }

    #[test]
    fn a_change_carries_the_commit_and_its_author_and_committer_as_git_printed_them() {
        let output = record(
            &format!("100644 100644 {BLOB_A} {BLOB_B} M"),
            &[b"retry.ts"],
        );

        let changes = parse_log(&output).unwrap();

        assert_eq!(
            changes,
            [FileChange {
                commit: LEO.to_owned(),
                parents: vec![],
                summary: "Wait".to_owned(),
                author_name: "Leo".to_owned(),
                author_email: "leo@example.invalid".to_owned(),
                author_timestamp: 200,
                committer_name: "Ci".to_owned(),
                committer_email: "ci@example.invalid".to_owned(),
                committer_timestamp: 300,
                path: "retry.ts".to_owned(),
                path_bytes: None,
                change: Change::Edited,
            }]
        );
    }

    #[test]
    fn a_copy_names_the_file_it_began_as() {
        let output = record(
            &format!("100644 100644 {BLOB_A} {BLOB_A} C100"),
            &[b"retry.ts", b"backoff.ts"],
        );

        let changes = parse_log(&output).unwrap();

        assert_eq!(changes[0].path, "backoff.ts");
        assert_eq!(
            changes[0].change,
            Change::Copied {
                old_path: "retry.ts".to_owned(),
                old_path_bytes: None,
                edited: false,
            }
        );
    }

    #[test]
    fn a_change_of_type_reads_as_one() {
        let output = record(&format!("100644 120000 {BLOB_A} {BLOB_B} T"), &[b"link"]);

        let changes = parse_log(&output).unwrap();

        assert_eq!(changes[0].change, Change::TypeChanged);
    }

    #[test]
    fn a_path_that_is_not_utf8_keeps_its_bytes() {
        let output = record(
            &format!("100644 100644 {BLOB_A} {BLOB_B} M"),
            &[b"caf\xe9.ts"],
        );

        let changes = parse_log(&output).unwrap();

        assert_eq!(changes[0].path, "caf\\xe9.ts");
        assert_eq!(changes[0].path_bytes, Some(b"caf\xe9.ts".to_vec()));
    }

    #[test]
    fn a_root_commit_has_no_parents_and_a_merge_has_each_of_its_own() {
        let mut output = record(
            &format!("000000 100644 {BLOB_A} {BLOB_B} A"),
            &[b"retry.ts"],
        );
        let merge = record(
            &format!("100644 100644 {BLOB_A} {BLOB_B} M"),
            &[b"retry.ts"],
        );
        let merge = String::from_utf8(merge).unwrap().replacen(
            &format!("{LEO}\0\0"),
            &format!("{LEO}\0{BLOB_A} {BLOB_B}\0"),
            1,
        );
        output.splice(0..0, merge.into_bytes());

        let changes = parse_log(&output).unwrap();

        let parents: Vec<&[String]> = changes.iter().map(|c| c.parents.as_slice()).collect();
        assert_eq!(
            parents,
            [&[BLOB_A.to_owned(), BLOB_B.to_owned()][..], &[][..]]
        );
    }

    #[test]
    fn a_status_trunk_does_not_know_is_refused() {
        let output = record(
            &format!("100644 100644 {BLOB_A} {BLOB_B} X"),
            &[b"retry.ts"],
        );

        let error = parse_log(&output).unwrap_err();

        assert_eq!(error.code, "file_history_output");
    }

    #[test]
    fn a_commit_without_its_change_is_refused() {
        let output = format!(
            "\x1e{LEO}\0\0Leo\0leo@example.invalid\x00200\0Ci\0ci@example.invalid\x00300\0Wait\0"
        );

        let error = parse_log(output.as_bytes()).unwrap_err();

        assert_eq!(error.code, "file_history_output");
    }
}
