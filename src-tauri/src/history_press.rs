//! What a press on a view's lines follows: the uncommitted changes the line origin
//! walks above the newest commit, and the history starts below it that the user's
//! git reads from.

use std::ops::RangeInclusive;
use std::path::Path;

use git2::Oid;
use serde::{Deserialize, Serialize};
use trunk_git::error::TrunkError;
use trunk_git::line_origin::{OriginOptions, Refusal, UncommittedChange};
use trunk_git::press::{Press, PressStart, PressStep, Trail, line_at, press, press_with_trail};
use trunk_git::refs::branch_at;
use trunk_git::repository::display_git_path;
use trunk_git::shown_file::{ShownFile, commits_below, version_of, working_tree_read};
use trunk_git::staging::git_path;
use trunk_git::status::{Listing, listing};

use crate::boundary::Boundary;
use crate::file_history::run_log;
use crate::line_credit::{ShownLines, refuse_git_dir, version_changed};
use trunk_review::reviewdb::stale::{BlockLines, block_lines};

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
    /// The pressed line as the view drew it, for a press on characters of one line.
    /// The press then answers with the line's trail.
    pub drawn: Option<String>,
}

/// What a press follows, or why the file's lines have no origin Trunk can name.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum HistoryPress {
    Pressed {
        steps: Vec<ShownStep>,
        starts: Vec<Named<PressStart>>,
        /// The trail of the drawn line, for a press on characters.
        #[serde(skip_serializing_if = "Option::is_none")]
        trail: Option<DrawnTrail>,
    },
    Refused {
        reason: Refusal,
    },
}

/// The trail of a line a view drew, with the line as Git's checkout wrote it where
/// the view drew that in place of the line Git stores.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct DrawnTrail {
    #[serde(flatten)]
    pub trail: Trail,
    pub checkout: Option<String>,
}

/// A history start with the branch whose tip it is, which tells the sides of a merge
/// apart by the names the user gave them. A start no one branch ends at has none.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Named<T> {
    #[serde(flatten)]
    pub start: T,
    pub branch: Option<String>,
}

fn named<T>(repo: &git2::Repository, commit: Oid, start: T) -> Named<T> {
    Named {
        start,
        branch: branch_at(repo, commit),
    }
}

/// A change a press passed through, and whether the staging views leave it out, as
/// they leave out an edit to a skip-worktree file and the text of a file git ignores.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ShownStep {
    #[serde(flatten)]
    pub step: PressStep,
    pub unlisted: bool,
}

/// `step`, marked where `listed` says the staging views leave its change out. A
/// stash or a review keeps its change out of the staging views by design, so
/// neither is marked.
const fn shown_step(step: PressStep, listed: Listing) -> ShownStep {
    let unlisted = match step.change {
        UncommittedChange::Staged => !listed.staged,
        UncommittedChange::Unstaged | UncommittedChange::Untracked => !listed.unstaged,
        UncommittedChange::Stashed | UncommittedChange::KeptByReview => false,
    };
    ShownStep { step, unlisted }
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
/// Returns `invalid_range` for drawn text pressed on a range of more than one line,
/// `version_changed` for drawn text that is neither the line Git stores nor the
/// working tree's line, and what [`ShownLines::version`] and [`press`] return.
pub fn press_of(dir: &Path, query: &PressQuery) -> Result<HistoryPress, TrunkError> {
    let shown = ShownLines {
        shown: query.shown,
        path: &query.path,
        lines: &query.lines,
        shown_id: query.shown_id,
    };
    let Some(drawn) = &query.drawn else {
        return match shown.version(dir)? {
            Ok(version) => {
                let press = press(&version, query.lines.clone(), query.origin)?;
                pressed(dir, query, press, None)
            }
            Err(reason) => Ok(HistoryPress::Refused { reason }),
        };
    };

    let line = *query.lines.start();
    if line != *query.lines.end() {
        return Err(TrunkError::new(
            "invalid_range",
            "Text a view drew is pressed on one line.",
        ));
    }
    // The working tree is read once, so its checkout form and the version Git stores
    // come from the same bytes.
    let read = if query.shown == ShownFile::WorkingTree {
        shown.working_tree_read(dir)?.map(|read| {
            let lines_agree = read.lines_agree();
            let checkout = Checkout {
                line: line_at(&read.bytes, line),
                lines_agree,
            };
            (read.version, Some(checkout))
        })
    } else {
        shown.version(dir)?.map(|version| (version, None))
    };
    let (version, checkout) = match read {
        Ok(read) => read,
        Err(reason) => return Ok(HistoryPress::Refused { reason }),
    };
    let Some(stored) = line_at(version.text(), line) else {
        return Err(version_changed(&query.path));
    };
    let checkout = match drawn_as(drawn, &stored, checkout.as_ref()) {
        Drawn::Stored => None,
        Drawn::Checkout => Some(drawn.clone()),
        Drawn::CheckoutLinesDiffer => {
            return Ok(HistoryPress::Refused {
                reason: Refusal::CheckoutLinesDiffer,
            });
        }
        Drawn::Neither => return Err(version_changed(&query.path)),
    };
    let (press, trail) = press_with_trail(&version, line, query.origin)?;
    pressed(dir, query, press, Some(DrawnTrail { trail, checkout }))
}

fn pressed(
    dir: &Path,
    query: &PressQuery,
    press: Press,
    trail: Option<DrawnTrail>,
) -> Result<HistoryPress, TrunkError> {
    let repo = git2::Repository::open(dir)?;
    let listed = match query.shown {
        ShownFile::WorkingTree | ShownFile::Index => listing(&repo, query.path.as_bytes())?,
        _ => Listing::default(),
    };
    Ok(HistoryPress::Pressed {
        steps: press
            .steps
            .into_iter()
            .map(|step| shown_step(step, listed))
            .collect(),
        starts: press
            .starts
            .into_iter()
            .map(|start| named(&repo, start.commit, start))
            .collect(),
        trail,
    })
}

/// The working tree's line at the pressed line's number, as Git's checkout wrote
/// it, and whether the working tree numbers its lines as Git stores them.
struct Checkout {
    line: Option<String>,
    lines_agree: bool,
}

/// What text a view drew for a line.
#[derive(Debug, PartialEq, Eq)]
enum Drawn {
    /// The line Git stores.
    Stored,
    /// The working tree's line, which Git's checkout wrote differently from the line
    /// Git stores, as it expands an `ident` keyword.
    Checkout,
    /// The working tree's line, in a file whose checkout form holds another count of
    /// lines than the form Git stores, so the line Git stores at that number is
    /// another line.
    CheckoutLinesDiffer,
    /// Neither, so the file changed since the view drew it.
    Neither,
}

/// What `drawn` is: the `stored` line, or the working tree's line `checkout` holds
/// where the side is the working tree.
fn drawn_as(drawn: &str, stored: &str, checkout: Option<&Checkout>) -> Drawn {
    if drawn == stored {
        return Drawn::Stored;
    }
    match checkout {
        Some(checkout) if checkout.line.as_deref() == Some(drawn) => {
            if checkout.lines_agree {
                Drawn::Checkout
            } else {
                Drawn::CheckoutLinesDiffer
            }
        }
        _ => Drawn::Neither,
    }
}

/// Where a current-file comment's block sits in the working tree now, or why it sits
/// nowhere.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PinnedLines {
    /// The block's lines, numbered from 1, in the version one read found, and that
    /// version's id, for the press on them to check it still draws.
    Found {
        first: u32,
        last: u32,
        shown_id: String,
    },
    /// The file no longer holds the block, or the working tree no longer holds the
    /// file, so the text changed since the comment.
    Gone,
    /// Git numbers the file's lines differently from the comment, because the file
    /// breaks lines with a lone CR.
    Unnumbered,
    /// Why the file has no lines to follow, whatever lines were asked for.
    Refused { reason: Refusal },
}

/// Where the `ordinal`-th occurrence of `block` sits in the working tree's `path`.
///
/// It is found in the file's bytes by the rule that decides whether the comment is
/// stale, and numbered in the version the line origin reads from the same read.
///
/// # Errors
///
/// Returns `invalid_path` for a path inside Git's own directory, and the git or file
/// system error when the working tree cannot be read.
pub fn pinned_lines(
    dir: &Path,
    path: &str,
    block: &str,
    ordinal: u32,
) -> Result<PinnedLines, TrunkError> {
    refuse_git_dir(path.as_bytes())?;
    let repo = git2::Repository::open(dir)?;
    let read = match working_tree_read(&repo, path) {
        Ok(Ok(read)) => read,
        Ok(Err(reason)) => return Ok(PinnedLines::Refused { reason }),
        Err(error) if error.code == "not_found" => return Ok(PinnedLines::Gone),
        Err(error) => return Err(error),
    };
    // The stale pass reads the file as text, so it finds no block in other bytes.
    let Ok(text) = std::str::from_utf8(&read.bytes) else {
        return Ok(PinnedLines::Gone);
    };
    Ok(match block_lines(text, block, ordinal) {
        BlockLines::Gone => PinnedLines::Gone,
        BlockLines::Unnumbered => PinnedLines::Unnumbered,
        BlockLines::At(_) if !read.lines_agree() => PinnedLines::Refused {
            reason: Refusal::CheckoutLinesDiffer,
        },
        BlockLines::At(lines) => PinnedLines::Found {
            first: *lines.start(),
            last: *lines.end(),
            shown_id: read.version.id()?.to_string(),
        },
    })
}

/// A commit's file File history reads from.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct FileStart {
    pub commit: String,
    pub path: String,
    /// The path as git holds it, where it is not UTF-8.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_bytes: Option<Vec<u8>>,
}

/// Where File history of a shown file reads from.
///
/// That is the starts of its lines in the line origin's chain, or, where none holds
/// a line, the commits it sits on, each at the path the file pairs with there, for
/// the user's git to check.
#[derive(Debug, PartialEq, Eq)]
pub enum Below {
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
    if starts.is_empty() {
        Ok(Below::Candidates(commits_below(&repo, shown, path)?))
    } else {
        Ok(Below::Starts(
            starts
                .into_iter()
                .map(|(commit, path)| (commit, path.into_bytes()))
                .collect(),
        ))
    }
}

/// The starts File history reads from.
///
/// They are the line origin's, or each candidate where the user's git names a
/// commit that touched the path, so a removed, recreated or unreadable file still
/// reaches its history. An empty list means nothing below was ever committed.
///
/// # Errors
///
/// Returns what [`git_path`], [`Boundary::reading`] and [`run_log`] return.
pub async fn file_starts(dir: &Path, below: Below) -> Result<Vec<Named<FileStart>>, TrunkError> {
    let kept = match below {
        Below::Starts(starts) => starts,
        Below::Candidates(candidates) => touched(dir, candidates).await?,
    };
    let repo = git2::Repository::open(dir)?;

    Ok(kept
        .into_iter()
        .map(|(commit, path)| named(&repo, commit, file_start((commit, path))))
        .collect())
}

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

fn file_start((commit, path): (Oid, Vec<u8>)) -> FileStart {
    let (path, path_bytes) = display_git_path(&path);
    FileStart {
        commit: commit.to_string(),
        path,
        path_bytes,
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use git2::build::CheckoutBuilder;
    use git2::{Repository, Signature, Time};
    use trunk_git::repository::index_entry;
    use trunk_git::test_repo::{
        assume_unchanged, commit_files_as, fixture, head_commit, skip_worktree, stage, stage_move,
    };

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
            drawn: None,
        }
    }

    fn drawn(shown: ShownFile, path: &str, line: u32, text: &str) -> PressQuery {
        let mut drawn = query(shown, path, line..=line);
        drawn.drawn = Some(text.to_owned());
        drawn
    }

    /// The trail a press on drawn text answers with.
    fn trail(dir: &Path, query: &PressQuery) -> DrawnTrail {
        match press_of(dir, query).unwrap() {
            HistoryPress::Pressed {
                trail: Some(trail), ..
            } => trail,
            other => panic!("no trail: {other:?}"),
        }
    }

    fn pressed(dir: &Path, query: &PressQuery) -> (Vec<ShownStep>, Vec<PressStart>) {
        let (steps, starts) = pressed_named(dir, query);
        (steps, starts.into_iter().map(|named| named.start).collect())
    }

    fn pressed_named(dir: &Path, query: &PressQuery) -> (Vec<ShownStep>, Vec<Named<PressStart>>) {
        match press_of(dir, query).unwrap() {
            HistoryPress::Pressed { steps, starts, .. } => (steps, starts),
            HistoryPress::Refused { reason } => panic!("refused: {reason:?}"),
        }
    }

    fn branches<T>(starts: &[Named<T>]) -> Vec<Option<&str>> {
        starts.iter().map(|named| named.branch.as_deref()).collect()
    }

    fn checked_out(repo: &Repository) -> String {
        repo.head().unwrap().shorthand().unwrap().to_owned()
    }

    /// A step's change and each hunk's removed and added lines.
    type Change<'a> = (UncommittedChange, Vec<(Vec<&'a str>, Vec<&'a str>)>);

    fn changes(steps: &[ShownStep]) -> Vec<Change<'_>> {
        steps
            .iter()
            .map(|ShownStep { step, .. }| {
                let hunks = step
                    .hunks
                    .iter()
                    .map(|hunk| {
                        (
                            hunk.removed.iter().map(String::as_str).collect(),
                            hunk.added.iter().map(String::as_str).collect(),
                        )
                    })
                    .collect();
                (step.change, hunks)
            })
            .collect()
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
        }
    }

    async fn history_starts(dir: &Path, shown: ShownFile, path: &[u8]) -> Vec<FileStart> {
        named_history_starts(dir, shown, path)
            .await
            .into_iter()
            .map(|named| named.start)
            .collect()
    }

    async fn named_history_starts(
        dir: &Path,
        shown: ShownFile,
        path: &[u8],
    ) -> Vec<Named<FileStart>> {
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

        assert_eq!(
            changes(&steps),
            [(UncommittedChange::Unstaged, vec![(vec![], vec!["new"])])]
        );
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
            [
                (UncommittedChange::Unstaged, vec![(vec!["X"], vec!["b"])]),
                (UncommittedChange::Staged, vec![(vec!["b"], vec!["X"])]),
            ]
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
            [
                (UncommittedChange::Unstaged, vec![(vec![], vec!["b"])]),
                (UncommittedChange::Staged, vec![(vec!["b"], vec![])]),
            ]
        );
        assert_eq!(starts, [start(head, "a.txt", Some(2..=2))]);
    }

    #[test]
    fn lists_a_deletion_inside_the_selection_and_follows_the_deleted_line() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\nc\n");
        write(dir.path(), "a.txt", "a\nc\n");

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 1..=2));

        assert_eq!(
            changes(&steps),
            [(UncommittedChange::Unstaged, vec![(vec!["b"], vec![])])]
        );
        assert_eq!(starts, [start(head, "a.txt", Some(1..=3))]);
    }

    #[test]
    fn follows_a_stashed_line_from_the_stashs_base() {
        let (dir, mut repo) = fixture();
        let base = committed(&repo, "a\nb\n");
        write(dir.path(), "a.txt", "a\nmine\n");
        let stash = repo.stash_save(&by("Mia", 300), "wip", None).unwrap();

        let (steps, starts) = pressed(dir.path(), &query(ShownFile::Stash(stash), "a.txt", 1..=2));

        assert_eq!(
            changes(&steps),
            [(UncommittedChange::Stashed, vec![(vec!["b"], vec!["mine"])])]
        );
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

        assert_eq!(
            changes(&steps),
            [(
                UncommittedChange::KeptByReview,
                vec![(vec![], vec!["kept"])]
            )]
        );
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
    fn names_the_branch_each_side_of_a_merge_is_known_by() {
        let (dir, repo) = fixture();
        let (_ours, theirs) = merging_into_a_rename(&repo);
        repo.branch("quiet", &repo.find_commit(theirs).unwrap(), false)
            .unwrap();

        let (_steps, starts) = pressed_named(dir.path(), &query(ShownFile::Index, "g", 4..=5));

        assert_eq!(
            branches(&starts),
            [Some(checked_out(&repo).as_str()), Some("quiet")]
        );
    }

    #[test]
    fn names_no_branch_for_a_side_no_branch_ends_at() {
        let (dir, repo) = fixture();
        merging_into_a_rename(&repo);

        let (_steps, starts) = pressed_named(dir.path(), &query(ShownFile::Index, "g", 4..=5));

        assert_eq!(branches(&starts), [Some(checked_out(&repo).as_str()), None]);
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

    fn located(dir: &Path, path: &str, block: &str, ordinal: u32) -> PinnedLines {
        pinned_lines(dir, path, block, ordinal).unwrap()
    }

    #[test]
    fn finds_a_pinned_block_where_the_working_tree_holds_it_now() {
        let (dir, _repo) = fixture();
        write(dir.path(), "notes.txt", "a\nb\nc\nd\n");

        let PinnedLines::Found {
            first,
            last,
            shown_id,
        } = located(dir.path(), "notes.txt", "c\nd", 0)
        else {
            panic!("the block was not found");
        };

        assert_eq!((first, last), (3, 4));
        let mut press = query(ShownFile::WorkingTree, "notes.txt", first..=last);
        press.shown_id = Some(Oid::from_str(&shown_id).unwrap());
        assert!(press_of(dir.path(), &press).is_ok());
    }

    #[test]
    fn finds_the_occurrence_of_a_pinned_block_its_ordinal_names() {
        let (dir, _repo) = fixture();
        write(dir.path(), "notes.txt", "x\ny\nx\n");

        assert!(matches!(
            located(dir.path(), "notes.txt", "x", 1),
            PinnedLines::Found {
                first: 3,
                last: 3,
                ..
            }
        ));
    }

    #[test]
    fn finds_a_pinned_block_in_a_file_with_crlf_endings() {
        let (dir, _repo) = fixture();
        write(dir.path(), "notes.txt", "a\r\nb\r\nc\r\n");

        assert!(matches!(
            located(dir.path(), "notes.txt", "b\nc", 0),
            PinnedLines::Found {
                first: 2,
                last: 3,
                ..
            }
        ));
    }

    #[test]
    fn numbers_no_pinned_block_in_a_file_that_breaks_lines_with_a_lone_cr() {
        let (dir, _repo) = fixture();
        write(dir.path(), "notes.txt", "x\ry\nb\nc\n");

        assert_eq!(
            located(dir.path(), "notes.txt", "b", 0),
            PinnedLines::Unnumbered
        );
    }

    #[test]
    fn finds_a_pinned_block_holding_an_expanded_id_git_collapses() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[
                (".gitattributes", Some("*.txt ident\n")),
                ("notes.txt", Some("$Id$\nb\n")),
            ],
            &by("Mia", 100),
            "One",
        );
        let expanded = "$Id: 0123456789abcdef0123456789abcdef01234567 $\nb\n";
        write(dir.path(), "notes.txt", expanded);

        assert!(matches!(
            located(
                dir.path(),
                "notes.txt",
                "$Id: 0123456789abcdef0123456789abcdef01234567 $\nb",
                0
            ),
            PinnedLines::Found {
                first: 1,
                last: 2,
                ..
            }
        ));
    }

    #[test]
    fn says_a_pinned_block_the_file_no_longer_holds_is_gone() {
        let (dir, _repo) = fixture();
        write(dir.path(), "notes.txt", "a\nb, edited\n");

        assert_eq!(located(dir.path(), "notes.txt", "b", 0), PinnedLines::Gone);
    }

    #[test]
    fn says_a_pinned_block_of_a_file_the_working_tree_no_longer_holds_is_gone() {
        let (dir, _repo) = fixture();

        assert_eq!(located(dir.path(), "notes.txt", "b", 0), PinnedLines::Gone);
    }

    #[test]
    fn says_why_a_pinned_block_of_a_binary_file_has_no_lines_to_follow() {
        let (dir, _repo) = fixture();
        write(dir.path(), "notes.txt", "a\0b\n");

        assert_eq!(
            located(dir.path(), "notes.txt", "a", 0),
            PinnedLines::Refused {
                reason: Refusal::Binary
            }
        );
    }

    #[test]
    fn refuses_to_locate_a_block_inside_gits_own_directory() {
        let (dir, _repo) = fixture();

        assert_eq!(
            pinned_lines(dir.path(), ".git/config", "a", 0)
                .unwrap_err()
                .code,
            "invalid_path"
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

    /// Each step's change, and whether the staging views leave it out.
    fn listings(steps: &[ShownStep]) -> Vec<(UncommittedChange, bool)> {
        steps
            .iter()
            .map(|shown| (shown.step.change, shown.unlisted))
            .collect()
    }

    #[test]
    fn marks_no_change_the_staging_views_list() {
        let (dir, repo) = fixture();
        committed(&repo, "a\nb\n");
        stage(&repo, &[("a.txt", "a\nX\n")]);
        write(dir.path(), "a.txt", "a\nX\nY\n");

        let (steps, _) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=3));

        assert_eq!(
            listings(&steps),
            [
                (UncommittedChange::Unstaged, false),
                (UncommittedChange::Staged, false)
            ]
        );
    }

    #[test]
    fn marks_no_staged_change_on_the_index_the_staged_view_lists() {
        let (dir, repo) = fixture();
        committed(&repo, "a\n");
        stage(&repo, &[("a.txt", "a\nb\n")]);

        let (steps, _) = pressed(dir.path(), &query(ShownFile::Index, "a.txt", 2..=2));

        assert_eq!(listings(&steps), [(UncommittedChange::Staged, false)]);
    }

    #[test]
    fn marks_an_edit_to_a_skip_worktree_file_the_staging_views_leave_out() {
        let (dir, repo) = fixture();
        committed(&repo, "a\n");
        skip_worktree(&repo, "a.txt");
        write(dir.path(), "a.txt", "a\nb\n");

        let (steps, _) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

        assert_eq!(listings(&steps), [(UncommittedChange::Unstaged, true)]);
    }

    #[test]
    fn marks_an_edit_to_a_file_git_assumes_unchanged_the_staging_views_leave_out() {
        let (dir, repo) = fixture();
        committed(&repo, "a\n");
        assume_unchanged(&repo, "a.txt");
        write(dir.path(), "a.txt", "a\nb\n");

        let (steps, _) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

        assert_eq!(listings(&steps), [(UncommittedChange::Unstaged, true)]);
    }

    #[test]
    fn marks_no_file_git_does_not_track_yet() {
        let (dir, _repo) = fixture();
        write(dir.path(), "notes.txt", "a\n");

        let (steps, _) = pressed(
            dir.path(),
            &query(ShownFile::WorkingTree, "notes.txt", 1..=1),
        );

        assert_eq!(listings(&steps), [(UncommittedChange::Untracked, false)]);
    }

    #[test]
    fn marks_the_text_of_an_ignored_file_the_staging_views_leave_out() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[(".gitignore", Some(".env\n"))],
            &by("Mia", 100),
            "One",
        );
        write(dir.path(), ".env", "SECRET=1\n");

        let (steps, _) = pressed(dir.path(), &query(ShownFile::WorkingTree, ".env", 1..=1));

        assert_eq!(listings(&steps), [(UncommittedChange::Untracked, true)]);
    }

    #[test]
    fn marks_no_stashed_change() {
        let (dir, mut repo) = fixture();
        committed(&repo, "a\n");
        write(dir.path(), "a.txt", "a\nb\n");
        let stash = repo.stash_save(&by("Mia", 300), "wip", None).unwrap();

        let (steps, _) = pressed(dir.path(), &query(ShownFile::Stash(stash), "a.txt", 2..=2));

        assert_eq!(listings(&steps), [(UncommittedChange::Stashed, false)]);
    }

    #[test]
    fn serializes_steps_hunks_and_starts_for_the_view() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\n");
        write(dir.path(), "a.txt", "a\nnew\nb\n");

        let press = press_of(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2)).unwrap();

        assert_eq!(
            serde_json::to_value(&press).unwrap(),
            serde_json::json!({
                "status": "pressed",
                "steps": [{
                    "change": "unstaged",
                    "unlisted": false,
                    "hunk_count": 1,
                    "hunks": [{
                        "old_start": 1, "old_lines": 0, "new_start": 2, "new_lines": 1,
                        "removed": [], "added": ["new"],
                    }],
                }],
                "starts": [{
                    "commit": head.to_string(),
                    "path": "a.txt",
                    "lines": null,
                    "branch": checked_out(&repo),
                }],
            })
        );
    }

    /// A file `ident` collapses, whose working tree holds its first line expanded.
    fn expanded_id(repo: &Repository, dir: &Path) -> &'static str {
        commit_files_as(
            repo,
            &[
                (".gitattributes", Some("*.txt ident\n")),
                ("notes.txt", Some("$Id$\nb\n")),
            ],
            &by("Mia", 100),
            "One",
        );
        let expanded = "$Id: 0123456789abcdef0123456789abcdef01234567 $";
        write(dir, "notes.txt", &format!("{expanded}\nb\n"));
        expanded
    }

    #[test]
    fn answers_with_the_line_git_checkout_wrote_where_the_view_drew_it() {
        let (dir, repo) = fixture();
        let expanded = expanded_id(&repo, dir.path());

        let found = trail(
            dir.path(),
            &drawn(ShownFile::WorkingTree, "notes.txt", 1, expanded),
        );

        assert_eq!(found.checkout.as_deref(), Some(expanded));
        assert_eq!(found.trail.lines[0].text.as_deref(), Some("$Id$"));
    }

    #[test]
    fn answers_with_no_checkout_where_the_view_drew_the_line_git_stores() {
        let (dir, repo) = fixture();
        expanded_id(&repo, dir.path());

        let found = trail(
            dir.path(),
            &drawn(ShownFile::WorkingTree, "notes.txt", 1, "$Id$"),
        );

        assert_eq!(found.checkout, None);
    }

    #[test]
    fn answers_with_no_checkout_for_a_crlf_line_drawn_without_its_ending() {
        let (dir, repo) = fixture();
        committed(&repo, "a\r\nb\r\n");

        let found = trail(dir.path(), &drawn(ShownFile::WorkingTree, "a.txt", 2, "b"));

        assert_eq!(found.checkout, None);
        assert_eq!(found.trail.lines[0].text.as_deref(), Some("b"));
    }

    #[test]
    fn refuses_drawn_text_that_is_neither_the_stored_line_nor_the_checkout() {
        let (dir, repo) = fixture();
        expanded_id(&repo, dir.path());

        let error = press_of(
            dir.path(),
            &drawn(ShownFile::WorkingTree, "notes.txt", 1, "other"),
        )
        .unwrap_err();

        assert_eq!(error.code, "version_changed");
    }

    #[test]
    fn refuses_drawn_text_on_a_working_tree_the_view_did_not_draw() {
        let (dir, repo) = fixture();
        expanded_id(&repo, dir.path());
        let mut query = drawn(ShownFile::WorkingTree, "notes.txt", 2, "b");
        query.shown_id = Some(Oid::ZERO_SHA1);

        assert_eq!(
            press_of(dir.path(), &query).unwrap_err().code,
            "version_changed"
        );
    }

    #[test]
    fn refuses_drawn_text_on_a_commit_that_is_not_the_stored_line() {
        let (dir, repo) = fixture();
        committed(&repo, "a\n");

        let error = press_of(dir.path(), &drawn(ShownFile::Head, "a.txt", 1, "b")).unwrap_err();

        assert_eq!(error.code, "version_changed");
    }

    #[test]
    fn refuses_drawn_text_pressed_on_more_than_one_line() {
        let (dir, repo) = fixture();
        committed(&repo, "a\nb\n");
        let mut query = query(ShownFile::Head, "a.txt", 1..=2);
        query.drawn = Some("a".to_owned());

        assert_eq!(
            press_of(dir.path(), &query).unwrap_err().code,
            "invalid_range"
        );
    }

    #[test]
    fn tells_how_the_view_drew_a_line() {
        let checkout = |line: &str, lines_agree| Checkout {
            line: Some(line.to_owned()),
            lines_agree,
        };

        let past_the_end = Checkout {
            line: None,
            lines_agree: false,
        };
        let cases = [
            ("stored, off the working tree", "a", None, Drawn::Stored),
            ("stored", "a", Some(checkout("b", true)), Drawn::Stored),
            ("checkout", "b", Some(checkout("b", true)), Drawn::Checkout),
            (
                "checkout, lines differ",
                "b",
                Some(checkout("b", false)),
                Drawn::CheckoutLinesDiffer,
            ),
            ("neither", "c", Some(checkout("b", true)), Drawn::Neither),
            ("other, off the working tree", "b", None, Drawn::Neither),
            (
                "past the checkout's end",
                "b",
                Some(past_the_end),
                Drawn::Neither,
            ),
        ];

        for (case, drawn, checkout, expected) in cases {
            assert_eq!(drawn_as(drawn, "a", checkout.as_ref()), expected, "{case}");
        }
    }

    #[test]
    fn serializes_the_trail_of_drawn_text_for_the_view() {
        let (dir, repo) = fixture();
        let head = committed(&repo, "a\nb\n");
        write(dir.path(), "a.txt", "a\nB\n");

        let press = press_of(dir.path(), &drawn(ShownFile::WorkingTree, "a.txt", 2, "B")).unwrap();

        let json = serde_json::to_value(&press).unwrap();
        assert_eq!(
            json["trail"],
            serde_json::json!({
                "versions": [
                    { "kind": "change", "change": "unstaged" },
                    { "kind": "change", "change": "staged" },
                    { "kind": "start", "commit": head.to_string(), "path": "a.txt" },
                ],
                "lines": [
                    {
                        "version": 0, "line": 2, "text": "B",
                        "fate": { "kind": "replaced", "by": [{ "hunk": 0, "at": 0 }] },
                    },
                    { "version": 1, "line": 2, "text": "b", "fate": { "kind": "kept", "below": 2 } },
                    { "version": 2, "line": 2, "text": "b", "fate": { "kind": "at_start" } },
                ],
                "hunks": [{ "below": 1, "removed": [1], "added": [0] }],
                "checkout": null,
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
                    "branch": checked_out(&repo),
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
        async fn names_the_branch_each_side_of_a_merge_is_known_by() {
            let (dir, repo) = fixture();
            let (_ours, theirs) = merging_into_a_rename(&repo);
            repo.branch("quiet", &repo.find_commit(theirs).unwrap(), false)
                .unwrap();

            let starts = named_history_starts(dir.path(), ShownFile::Index, b"g").await;

            assert_eq!(
                branches(&starts),
                [Some(checked_out(&repo).as_str()), Some("quiet")]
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
