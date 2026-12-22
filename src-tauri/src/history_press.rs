//! What a press on a view's lines follows: the uncommitted changes the line origin
//! walks above the newest commit, and the history starts below it that the user's
//! git reads from.

use std::ops::RangeInclusive;
use std::path::Path;

use git2::Oid;
use serde::{Deserialize, Serialize};
use trunk_git::error::TrunkError;
use trunk_git::line_origin::{OriginOptions, Refusal, UncommittedChange};
use trunk_git::press::{Press, PressStart, press};
use trunk_git::repository::display_git_path;
use trunk_git::shown_file::{ShownFile, commits_below, file_at_head, version_of};
use trunk_git::staging::git_path;

use crate::boundary::Boundary;
use crate::file_history::{FileHistoryQuery, file_history, run_log};
use crate::line_credit::{ShownLines, refuse_git_dir};

/// A press on lines of the file one side of a view shows.
#[derive(Debug, Clone)]
pub struct PressQuery {
    pub shown: ShownFile,
    pub path: String,
    pub lines: RangeInclusive<u32>,
    /// The id of the version the view drew, when the view knows it.
    pub shown_id: Option<Oid>,
    /// The whitespace setting of the diffs the view draws.
    pub origin: OriginOptions,
}

/// What a press follows, or why the file's lines have no origin Trunk can name.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum HistoryPress {
    Pressed {
        steps: Vec<ShownStep>,
        starts: Vec<PressStart>,
    },
    Refused {
        reason: Refusal,
    },
}

/// A change a press passed through. The view names it and lists none of its hunks,
/// since the change's own diff shows them.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ShownStep {
    pub change: UncommittedChange,
}

/// A run of a file's lines, numbered from 1, the first and the last included.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
pub struct LineSpan {
    pub first: u32,
    pub last: u32,
}

/// The press `query` asks for in the repository at `dir`.
///
/// # Errors
///
/// Returns what [`ShownLines::version`] and [`press`] return.
pub fn press_of(dir: &Path, query: &PressQuery) -> Result<HistoryPress, TrunkError> {
    let shown = ShownLines {
        shown: query.shown,
        path: &query.path,
        lines: &query.lines,
        shown_id: query.shown_id,
    };
    match shown.version(dir)? {
        Ok(version) => {
            let press = press(&version, query.lines.clone(), query.origin)?;
            Ok(pressed(press))
        }
        Err(reason) => Ok(HistoryPress::Refused { reason }),
    }
}

fn pressed(press: Press) -> HistoryPress {
    HistoryPress::Pressed {
        steps: press
            .steps
            .into_iter()
            .map(|step| ShownStep {
                change: step.change,
            })
            .collect(),
        starts: press.starts,
    }
}

/// A commit's file File history reads from.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct FileStart {
    pub commit: String,
    pub path: String,
    /// The path as git holds it, where it is not UTF-8.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_bytes: Option<Vec<u8>>,
    /// The change of that history the shown commit made, or the newest one below a
    /// commit that left the file alone. None where the side shows no commit's file.
    pub change: Option<String>,
}

/// What a shown file sits on, for the user's git to check.
#[derive(Debug, PartialEq, Eq)]
pub struct Below {
    commits: Commits,
    /// The file on HEAD, where the side shows an older commit's.
    at_head: Option<(Oid, Vec<u8>)>,
    of_commit: bool,
}

/// The starts of a shown file's lines in the line origin's chain, or, where none
/// holds a line, the commits it sits on, each at the path the file pairs with there.
#[derive(Debug, PartialEq, Eq)]
enum Commits {
    Starts(Vec<(Oid, Vec<u8>)>),
    Candidates(Vec<(Oid, Vec<u8>)>),
}

/// What File history of `path`, as `shown` shows it, reads from. A path that is not
/// UTF-8 has no line origin, so its candidates are the commits it sits on.
///
/// # Errors
///
/// Returns `invalid_path` for a path inside Git's own directory, and the git or file
/// system error when the side cannot be read.
pub fn below(dir: &Path, shown: ShownFile, path: &[u8]) -> Result<Below, TrunkError> {
    refuse_git_dir(path)?;
    let repo = git2::Repository::open(dir)?;

    let starts = match std::str::from_utf8(path).map(|path| version_of(&repo, shown, path)) {
        Ok(Ok(Ok(version))) => trunk_git::press::file_history_starts(&version)?,
        Ok(Err(error)) if error.code != "not_found" => return Err(error),
        _ => Vec::new(),
    };
    let commits = if starts.is_empty() {
        Commits::Candidates(commits_below(&repo, shown, path)?)
    } else {
        Commits::Starts(
            starts
                .into_iter()
                .map(|(commit, path)| (commit, path.into_bytes()))
                .collect(),
        )
    };
    let at_head = match shown {
        ShownFile::Commit(commit) => file_at_head(&repo, commit, path)?,
        _ => None,
    };

    Ok(Below {
        commits,
        at_head,
        of_commit: matches!(shown, ShownFile::Commit(_)),
    })
}

/// The starts File history reads from.
///
/// They are the line origin's, or each candidate where the user's git names a
/// commit that touched the path, so a removed, recreated or unreadable file still
/// reaches its history. A commit's file is read from HEAD where that history holds
/// the commit's change, so the history is the same from every commit in it. An
/// empty list means nothing below was ever committed.
///
/// # Errors
///
/// Returns what [`git_path`], [`Boundary::reading`], [`run_log`] and
/// [`file_history`] return.
pub async fn file_starts(dir: &Path, below: Below) -> Result<Vec<FileStart>, TrunkError> {
    let kept = match below.commits {
        Commits::Starts(starts) => starts,
        Commits::Candidates(candidates) => touched(dir, candidates).await?,
    };
    if !below.of_commit {
        return Ok(kept.into_iter().map(|at| file_start(at, None)).collect());
    }

    let mut starts = Vec::new();
    for (commit, path) in kept {
        let change = newest_change(dir, commit, &path).await?;
        let at = match (&change, below.at_head.clone()) {
            (Some(change), Some(head)) if lists(dir, &head, *change).await => head,
            _ => (commit, path),
        };
        starts.push(file_start(at, change));
    }
    Ok(starts)
}

/// The newest change File history of `path` lists from `commit` back.
async fn newest_change(dir: &Path, commit: Oid, path: &[u8]) -> Result<Option<Oid>, TrunkError> {
    let query = FileHistoryQuery {
        commit,
        path,
        since: None,
        skip: 0,
        limit: 1,
    };
    let history = file_history(dir, &query).await?;

    history
        .changes
        .first()
        .map(|change| Oid::from_str(&change.commit).map_err(TrunkError::from))
        .transpose()
}

/// Whether File history from `head` lists `change`. A history git will not read that
/// far back lists nothing, so the caller reads from the shown commit instead.
async fn lists(dir: &Path, (head, path): &(Oid, Vec<u8>), change: Oid) -> bool {
    let query = FileHistoryQuery {
        commit: *head,
        path,
        since: Some(change),
        skip: 0,
        limit: MOST_LISTED,
    };
    let change = change.to_string();

    file_history(dir, &query)
        .await
        .is_ok_and(|history| history.changes.iter().any(|listed| listed.commit == change))
}

/// How many changes newer than the shown commit's the history reads to reach it. Past
/// that the reader would scroll through more rows than the list is of use for.
const MOST_LISTED: u32 = 1000;

/// Each candidate where the user's git names a commit that touched the path.
async fn touched(
    dir: &Path,
    candidates: Vec<(Oid, Vec<u8>)>,
) -> Result<Vec<(Oid, Vec<u8>)>, TrunkError> {
    let mut kept = Vec::new();
    for (commit, path) in candidates {
        let boundary = Boundary::reading(dir, commit, &path)?;
        let mut git = boundary.git();
        git.args(["-c", "log.showSignature=false"])
            .args(["log", "-1", "--format=%H"])
            .arg(commit.to_string())
            .arg("--")
            .arg(git_path(&path)?);
        if !run_log(git, &boundary).await?.trim_ascii().is_empty() {
            kept.push((commit, path));
        }
    }
    Ok(kept)
}

fn file_start((commit, path): (Oid, Vec<u8>), change: Option<Oid>) -> FileStart {
    let (path, path_bytes) = display_git_path(&path);
    FileStart {
        commit: commit.to_string(),
        path,
        path_bytes,
        change: change.map(|change| change.to_string()),
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use git2::build::CheckoutBuilder;
    use git2::{Repository, Signature, Time};
    use trunk_git::repository::index_entry;
    use trunk_git::test_repo::{commit_files_as, fixture, head_commit, stage, stage_move};

    fn by(name: &str, seconds: i64) -> Signature<'static> {
        Signature::new(
            name,
            &format!("{name}@example.invalid"),
            &Time::new(seconds, 0),
        )
        .unwrap()
    }

    fn query(shown: ShownFile, path: &str, lines: RangeInclusive<u32>) -> PressQuery {
        PressQuery {
            shown,
            path: path.to_owned(),
            lines,
            shown_id: None,
            origin: OriginOptions {
                ignore_whitespace: false,
            },
        }
    }

    fn pressed(dir: &Path, query: &PressQuery) -> (Vec<ShownStep>, Vec<PressStart>) {
        match press_of(dir, query).unwrap() {
            HistoryPress::Pressed { steps, starts, .. } => (steps, starts),
            HistoryPress::Refused { reason } => panic!("refused: {reason:?}"),
        }
    }

    fn changes(steps: &[ShownStep]) -> Vec<UncommittedChange> {
        steps.iter().map(|step| step.change).collect()
    }

    fn start(commit: Oid, path: &str, lines: Option<RangeInclusive<u32>>) -> PressStart {
        PressStart {
            commit,
            path: path.to_owned(),
            lines,
        }
    }

    fn file_start(commit: Oid, path: &str) -> FileStart {
        FileStart {
            commit: commit.to_string(),
            path: path.to_owned(),
            path_bytes: None,
            change: None,
        }
    }

    /// The start at `commit` that lists `change`, for a file a commit shows.
    fn start_listing(commit: Oid, path: &str, change: Oid) -> FileStart {
        FileStart {
            change: Some(change.to_string()),
            ..file_start(commit, path)
        }
    }

    async fn history_starts(dir: &Path, shown: ShownFile, path: &[u8]) -> Vec<FileStart> {
        let below = below(dir, shown, path).unwrap();
        file_starts(dir, below).await.unwrap()
    }

    fn committed(repo: &Repository, text: &str) -> Oid {
        commit_files_as(repo, &[("a.txt", Some(text))], &by("Mia", 100), "One");
        head_commit(repo)
    }

    fn write(dir: &Path, path: &str, text: &str) {
        std::fs::write(dir.join(path), text).unwrap();
    }

    #[test]
    fn follows_a_commits_lines_from_that_commit() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\nc\n");

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::Head, "a.txt", 2..=3));

        assert_eq!(changes(&steps), []);
        assert_eq!(starts, [start(head, "a.txt", Some(2..=3))]);
    }

    #[test]
    fn lists_an_unstaged_line_and_offers_the_file_it_was_typed_into() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\n");
        write(dir.path(), "a.txt", "a\nnew\nb\n");

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

        assert_eq!(changes(&steps), [UncommittedChange::Unstaged]);
        assert_eq!(starts, [start(head, "a.txt", None)]);
    }

    #[test]
    fn lists_both_changes_of_a_staged_line_the_working_tree_changed_back() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\n");
        stage(&repo, &[("a.txt", "a\nX\n")]);
        write(dir.path(), "a.txt", "a\nb\n");

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

        assert_eq!(
            changes(&steps),
            [UncommittedChange::Unstaged, UncommittedChange::Staged]
        );
        assert_eq!(starts, [start(head, "a.txt", Some(2..=2))]);
    }

    #[test]
    fn lists_both_changes_of_a_line_unstaged_removed_and_typed_back() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\nc\n");
        stage(&repo, &[("a.txt", "a\nc\n")]);
        write(dir.path(), "a.txt", "a\nb\nc\n");

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

        assert_eq!(
            changes(&steps),
            [UncommittedChange::Unstaged, UncommittedChange::Staged]
        );
        assert_eq!(starts, [start(head, "a.txt", Some(2..=2))]);
    }

    #[test]
    fn lists_a_deletion_inside_the_selection_and_follows_the_deleted_line() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\nc\n");
        write(dir.path(), "a.txt", "a\nc\n");

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 1..=2));

        assert_eq!(changes(&steps), [UncommittedChange::Unstaged]);
        assert_eq!(starts, [start(head, "a.txt", Some(1..=3))]);
    }

    #[test]
    fn follows_a_stashed_line_from_the_stashs_base() {
        let (dir, mut repo) = fixture();
        let base = committed(&repo, "a\nb\n");
        write(dir.path(), "a.txt", "a\nmine\n");
        let stash = repo.stash_save(&by("Mia", 300), "wip", None).unwrap();

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::Stash(stash), "a.txt", 1..=2));

        assert_eq!(changes(&steps), [UncommittedChange::Stashed]);
        assert_eq!(starts, [start(base, "a.txt", Some(1..=2))]);
    }

    #[test]
    fn follows_a_reviews_kept_line_from_the_snapshots_parent() {
        let (dir, repo) = fixture();
        let parent = committed(&repo, "a\n");
        commit_files_as(
            &repo,
            &[("a.txt", Some("a\nkept\n"))],
            &by("Trunk", 200),
            "Snapshot",
        );
        let snapshot = head_commit(&repo);

        let (steps, starts) = pressed(
            dir.path(),
            &query(ShownFile::Snapshot(snapshot), "a.txt", 2..=2),
        );

        assert_eq!(changes(&steps), [UncommittedChange::KeptByReview]);
        assert_eq!(starts, [start(parent, "a.txt", None)]);
    }

    #[test]
    fn follows_a_line_across_a_staged_rename() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("old.txt", Some("1\n2\n3\n4\n5\n"))],
            &by("Mia", 100),
            "One",
        );
        let head = head_commit(&repo);
        stage_move(&repo, "old.txt", "new.txt");

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::Index, "new.txt", 3..=3));

        assert_eq!(changes(&steps), []);
        assert_eq!(starts, [start(head, "old.txt", Some(3..=3))]);
    }

    /// A merge in progress where ours renamed `f` to `g` and theirs changed line 5 of
    /// `f`, so the index holds theirs's line in `g`.
    fn merging_into_a_rename(repo: &Repository) -> (Oid, Oid) {
        commit_files_as(
            repo,
            &[("f", Some("1\n2\n3\n4\n5\n6\n"))],
            &by("Mia", 100),
            "One",
        );
        let base = head_commit(repo);
        commit_files_as(
            repo,
            &[("f", Some("1\n2\n3\n4\nTHEIRS\n6\n"))],
            &by("Leo", 200),
            "Theirs",
        );
        let theirs = head_commit(repo);
        repo.reset(
            repo.find_commit(base).unwrap().as_object(),
            git2::ResetType::Hard,
            None,
        )
        .unwrap();
        commit_files_as(
            repo,
            &[("f", None), ("g", Some("1\n2\n3\n4\n5\n6\n"))],
            &by("Mia", 300),
            "Rename",
        );
        let ours = head_commit(repo);
        let theirs_commit = repo.find_annotated_commit(theirs).unwrap();
        repo.merge(
            &[&theirs_commit],
            None,
            Some(CheckoutBuilder::new().force()),
        )
        .unwrap();
        (ours, theirs)
    }

    #[test]
    fn follows_a_merged_in_line_from_the_merged_commit_at_its_own_path() {
        let (dir, repo) = fixture();
        let (_ours, theirs) = merging_into_a_rename(&repo);

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::Index, "g", 5..=5));

        assert_eq!(changes(&steps), []);
        assert_eq!(starts, [start(theirs, "f", Some(5..=5))]);
    }

    #[test]
    fn follows_each_side_of_a_merge_from_its_own_path() {
        let (dir, repo) = fixture();
        let (ours, theirs) = merging_into_a_rename(&repo);

        let (_steps, starts) = pressed(dir.path(), &query(ShownFile::Index, "g", 4..=5));

        assert_eq!(
            starts,
            [
                start(ours, "g", Some(4..=4)),
                start(theirs, "f", Some(5..=5))
            ]
        );
    }

    #[test]
    fn says_why_a_binary_file_has_no_lines_to_follow() {
        let (dir, repo) = fixture();
        committed(&repo, "a\0b\n");

        assert_eq!(
            press_of(dir.path(), &query(ShownFile::Head, "a.txt", 1..=1)).unwrap(),
            HistoryPress::Refused {
                reason: Refusal::Binary
            }
        );
    }

    #[test]
    fn refuses_a_press_on_a_version_the_view_did_not_draw() {
        let (dir, repo) = fixture();
        committed(&repo, "a\n");
        let mut query = query(ShownFile::Head, "a.txt", 1..=1);
        query.shown_id = Some(Oid::ZERO_SHA1);

        assert_eq!(
            press_of(dir.path(), &query).unwrap_err().code,
            "version_changed"
        );
    }

    #[test]
    fn refuses_lines_past_the_end_of_the_file() {
        let (dir, repo) = fixture();
        committed(&repo, "a\n");

        let error = press_of(dir.path(), &query(ShownFile::Head, "a.txt", 1..=2)).unwrap_err();

        assert_eq!(error.code, "version_changed");
    }

    #[test]
    fn serializes_steps_and_starts_for_the_view() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\n");
        write(dir.path(), "a.txt", "a\nnew\nb\n");

        let press = press_of(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2)).unwrap();

        assert_eq!(
            serde_json::to_value(&press).unwrap(),
            serde_json::json!({
                "status": "pressed",
                "steps": [{ "change": "unstaged" }],
                "starts": [{
                    "commit": head.to_string(),
                    "path": "a.txt",
                    "lines": null,
                }],
            })
        );
    }

    #[test]
    fn serializes_the_block_a_start_follows_as_a_span() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\nc\n");

        let press = press_of(dir.path(), &query(ShownFile::Head, "a.txt", 2..=3)).unwrap();

        assert_eq!(
            serde_json::to_value(&press).unwrap(),
            serde_json::json!({
                "status": "pressed",
                "steps": [],
                "starts": [{
                    "commit": head.to_string(),
                    "path": "a.txt",
                    "lines": { "first": 2, "last": 3 },
                }],
            })
        );
    }

    mod file_history_starts {
        use super::*;

        #[tokio::test]
        async fn reads_a_commits_file_from_that_commit() {
            let (dir, repo) = fixture();
            let head = committed(&repo, "a\n");

            assert_eq!(
                history_starts(dir.path(), ShownFile::Head, b"a.txt").await,
                [file_start(head, "a.txt")]
            );
        }

        #[tokio::test]
        async fn reads_a_staged_rename_from_the_path_it_left() {
            let (dir, repo) = fixture();
            commit_files_as(
                &repo,
                &[("old.txt", Some("1\n2\n3\n4\n5\n"))],
                &by("Mia", 100),
                "One",
            );
            let head = head_commit(&repo);
            stage_move(&repo, "old.txt", "new.txt");

            assert_eq!(
                history_starts(dir.path(), ShownFile::WorkingTree, b"new.txt").await,
                [file_start(head, "old.txt")]
            );
        }

        #[tokio::test]
        async fn reads_a_file_removed_from_the_index_from_the_commit_it_left() {
            let (dir, repo) = fixture();
            let head = committed(&repo, "a\n");
            let mut index = repo.index().unwrap();
            index.remove_path(Path::new("a.txt")).unwrap();
            index.write().unwrap();

            assert_eq!(
                history_starts(dir.path(), ShownFile::WorkingTree, b"a.txt").await,
                [file_start(head, "a.txt")]
            );
        }

        #[tokio::test]
        async fn reads_a_file_deleted_from_the_working_tree_from_the_commit_it_left() {
            let (dir, repo) = fixture();
            let head = committed(&repo, "a\n");
            std::fs::remove_file(dir.path().join("a.txt")).unwrap();

            assert_eq!(
                history_starts(dir.path(), ShownFile::WorkingTree, b"a.txt").await,
                [file_start(head, "a.txt")]
            );
        }

        // Git names a path by its bytes, which only a Unix argument list carries.
        #[cfg(unix)]
        #[tokio::test]
        async fn reads_a_staged_rename_from_a_path_that_is_not_utf8() {
            let (dir, repo) = fixture();
            let blob = repo.blob(b"a\n").unwrap();
            let mut index = repo.index().unwrap();
            index
                .add(&index_entry(b"caf\xe9.txt", blob, 0o100_644))
                .unwrap();
            let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
            let commit = repo
                .commit(
                    Some("HEAD"),
                    &by("Mia", 100),
                    &by("Mia", 100),
                    "One",
                    &tree,
                    &[],
                )
                .unwrap();
            index.clear().unwrap();
            index
                .add(&index_entry(b"cafe.txt", blob, 0o100_644))
                .unwrap();
            index.write().unwrap();

            assert_eq!(
                history_starts(dir.path(), ShownFile::Index, b"cafe.txt").await,
                [FileStart {
                    commit: commit.to_string(),
                    path: "caf\\xe9.txt".to_owned(),
                    path_bytes: Some(b"caf\xe9.txt".to_vec()),
                    change: None,
                }]
            );
        }

        #[tokio::test]
        async fn reads_a_binary_file_from_the_commit_it_sits_on() {
            let (dir, repo) = fixture();
            let head = committed(&repo, "a\0b\n");

            assert_eq!(
                history_starts(dir.path(), ShownFile::Head, b"a.txt").await,
                [file_start(head, "a.txt")]
            );
        }

        #[tokio::test]
        async fn reads_each_side_of_a_merge_from_its_own_path() {
            let (dir, repo) = fixture();
            let (ours, theirs) = merging_into_a_rename(&repo);

            assert_eq!(
                history_starts(dir.path(), ShownFile::Index, b"g").await,
                [file_start(ours, "g"), file_start(theirs, "f")]
            );
        }

        #[tokio::test]
        async fn reads_nothing_for_a_file_never_committed() {
            let (dir, repo) = fixture();
            committed(&repo, "a\n");
            write(dir.path(), "new.txt", "x\n");

            assert_eq!(
                history_starts(dir.path(), ShownFile::WorkingTree, b"new.txt").await,
                []
            );
        }

        /// Commits `files` one second after HEAD and returns the commit.
        fn next(repo: &Repository, files: &[(&str, Option<&str>)]) -> Oid {
            let after = repo.head().ok().map_or(100, |head| {
                head.peel_to_commit().unwrap().time().seconds() + 1
            });
            commit_files_as(repo, files, &by("Mia", after), "Next");
            head_commit(repo)
        }

        #[tokio::test]
        async fn reads_an_older_commits_file_from_head() {
            let (dir, repo) = fixture();
            let shown = next(&repo, &[("a.txt", Some("a\n"))]);
            next(&repo, &[("a.txt", Some("b\n"))]);
            let head = next(&repo, &[("other.txt", Some("x\n"))]);

            assert_eq!(
                history_starts(dir.path(), ShownFile::Commit(shown), b"a.txt").await,
                [start_listing(head, "a.txt", shown)]
            );
        }

        #[tokio::test]
        async fn names_the_newest_change_below_a_commit_that_left_the_file_alone() {
            let (dir, repo) = fixture();
            let change = next(&repo, &[("a.txt", Some("a\n"))]);
            let shown = next(&repo, &[("other.txt", Some("x\n"))]);

            assert_eq!(
                history_starts(dir.path(), ShownFile::Commit(shown), b"a.txt").await,
                [start_listing(shown, "a.txt", change)]
            );
        }

        #[tokio::test]
        async fn reads_a_file_renamed_since_from_the_path_head_holds() {
            let (dir, repo) = fixture();
            let text = "1\n2\n3\n4\n5\n";
            let shown = next(&repo, &[("old.txt", Some(text))]);
            let head = next(&repo, &[("old.txt", None), ("new.txt", Some(text))]);

            assert_eq!(
                history_starts(dir.path(), ShownFile::Commit(shown), b"old.txt").await,
                [start_listing(head, "new.txt", shown)]
            );
        }

        #[tokio::test]
        async fn reads_a_deleted_file_from_head_with_the_commit_that_deleted_it() {
            let (dir, repo) = fixture();
            next(&repo, &[("a.txt", Some("a\n"))]);
            let deletion = next(&repo, &[("a.txt", None)]);
            let head = next(&repo, &[("other.txt", Some("x\n"))]);

            assert_eq!(
                history_starts(dir.path(), ShownFile::Commit(deletion), b"a.txt").await,
                [start_listing(head, "a.txt", deletion)]
            );
        }

        #[tokio::test]
        async fn reads_a_commit_head_does_not_reach_from_that_commit() {
            let (dir, repo) = fixture();
            let base = next(&repo, &[("a.txt", Some("a\n"))]);
            let aside = next(&repo, &[("a.txt", Some("aside\n"))]);
            repo.reset(
                repo.find_commit(base).unwrap().as_object(),
                git2::ResetType::Hard,
                None,
            )
            .unwrap();
            next(&repo, &[("a.txt", Some("b\n"))]);

            assert_eq!(
                history_starts(dir.path(), ShownFile::Commit(aside), b"a.txt").await,
                [start_listing(aside, "a.txt", aside)]
            );
        }

        #[tokio::test]
        async fn refuses_a_path_inside_gits_own_directory() {
            let (dir, repo) = fixture();
            committed(&repo, "a\n");

            assert_eq!(
                below(dir.path(), ShownFile::Head, b".git/config")
                    .unwrap_err()
                    .code,
                "invalid_path"
            );
        }
    }
}
