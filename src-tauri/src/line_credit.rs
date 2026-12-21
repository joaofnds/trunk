//! Who wrote each line a view shows.
//!
//! Above the newest commit the line origin names the uncommitted change that wrote
//! a line, or the history start that holds it. Below, the user's git blames the
//! start (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use git2::Oid;
use serde::Serialize;
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;
use trunk_git::line_origin::{
    LineOrigin, OriginOptions, Refusal, UncommittedChange, Version, line_origins,
};
use trunk_git::press::ranges;
use trunk_git::repository::stash_position;
use trunk_git::shown_file::{ShownFile, WorkingTreeRead, version_of, working_tree_read};
use trunk_review::reviewdb::minted::Provenance;

use crate::blame::{
    Blame, BlameCommit, BlameQuery, Credit, Detection, FileAtCommit, IgnoreLists, blame,
};

/// Lines of the file one side of a view shows, numbered from 1, both ends included.
#[derive(Debug, Clone)]
pub struct CreditQuery {
    pub shown: ShownFile,
    pub path: String,
    pub lines: RangeInclusive<u32>,
    /// The id of the version the view drew, when the view knows it. A different
    /// version on disk now would credit lines the view does not show.
    pub shown_id: Option<Oid>,
    /// The whitespace setting of the diffs the view draws, so a line the view shows
    /// as unchanged keeps its credit.
    pub origin: OriginOptions,
    pub ignore_lists: IgnoreLists,
    pub detection: Detection,
}

/// Who wrote each asked line, or why no line of the file can be credited.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LineCredits {
    Credited {
        runs: Vec<CreditRun>,
        /// Each commit a run credits, by its full oid.
        commits: BTreeMap<String, BlameCommit>,
    },
    Refused {
        reason: Refusal,
    },
}

/// Consecutive shown lines one source wrote.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CreditRun {
    /// The run's first line in the shown file, numbered from 1.
    pub line: u32,
    pub count: u32,
    #[serde(flatten)]
    pub source: RunSource,
}

/// What wrote a run: a commit, where the lines stood together, or an uncommitted
/// change.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunSource {
    Committed {
        commit: String,
        /// Where the run's first line stood in that commit.
        source_path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        source_path_bytes: Option<Vec<u8>>,
        source_line: u32,
        credit: Credit,
        /// The file as it stood in the parent the commit changed it from.
        #[serde(skip_serializing_if = "Option::is_none")]
        before: Option<FileAtCommit>,
    },
    Uncommitted {
        change: UncommittedChange,
    },
}

/// What one side of a view names: a file Trunk knows the kind of, or a commit that
/// may be a stash or a review's snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Shown(ShownFile),
    Commit(Oid),
}

/// The side `side` names.
///
/// # Errors
///
/// Returns `blame_rev` for a side that shows no file, and `invalid_oid` for a
/// commit named by something that is not an object id.
pub fn side_of(side: &RevSpec) -> Result<Side, TrunkError> {
    match side {
        RevSpec::Head => Ok(Side::Shown(ShownFile::Head)),
        RevSpec::Index => Ok(Side::Shown(ShownFile::Index)),
        RevSpec::WorkingTree => Ok(Side::Shown(ShownFile::WorkingTree)),
        RevSpec::Empty => Err(TrunkError::new(
            "blame_rev",
            "This side of the view shows no file.",
        )),
        RevSpec::Commit { oid } => Oid::from_str(oid)
            .map(Side::Commit)
            .map_err(|_| TrunkError::new("invalid_oid", format!("Not an object id: {oid}"))),
    }
}

/// The longest one press may take, its git runs together, since a served window
/// can ask for any span of any file.
pub const PRESS_DEADLINE: Duration = Duration::from_secs(30);

/// The turn presses on the repository at `dir` take, one at a time, so a served
/// window cannot start git runs without bound.
pub fn press_turn(dir: &Path) -> Arc<tokio::sync::Mutex<()>> {
    static TURNS: LazyLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> =
        LazyLock::new(Mutex::default);

    TURNS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .entry(dir.to_path_buf())
        .or_default()
        .clone()
}

/// What a view's commit side shows: a stash, a review's snapshot by its
/// `provenance` in the review store, or a commit.
///
/// # Errors
///
/// Returns the git error when the repository will not open, the stash list will
/// not read, or `oid` names no commit.
pub fn shown_commit(dir: &Path, oid: Oid, provenance: Provenance) -> Result<ShownFile, TrunkError> {
    let mut repo = git2::Repository::open(dir)?;
    if stash_position(&mut repo, oid)?.is_some() {
        return Ok(ShownFile::Stash(oid));
    }
    let commit = repo.find_commit(oid)?;

    Ok(if provenance.names_a_snapshot(&commit) {
        ShownFile::Snapshot(oid)
    } else {
        ShownFile::Commit(oid)
    })
}

/// The origin of each asked line, first line first, or why the file's lines have
/// none Trunk can name.
///
/// # Errors
///
/// Returns `version_changed` when the file differs from the version the view drew,
/// or the asked lines run past its end, and the git or file system error when the
/// side cannot be read.
pub fn origins_of(
    dir: &Path,
    query: &CreditQuery,
) -> Result<Result<Vec<LineOrigin>, Refusal>, TrunkError> {
    let shown = ShownLines {
        shown: query.shown,
        path: &query.path,
        lines: &query.lines,
        shown_id: query.shown_id,
    };
    let version = match shown.version(dir)? {
        Ok(version) => version,
        Err(refusal) => return Ok(Err(refusal)),
    };

    let (first, last) = (*query.lines.start(), *query.lines.end());
    let asked = line_origins(&version, query.origin)?
        .iter()
        .skip(first as usize - 1)
        .take((last - first + 1) as usize)
        .collect();
    Ok(Ok(asked))
}

/// Lines a view drew of one side's file, numbered from 1, both ends included.
pub struct ShownLines<'a> {
    pub shown: ShownFile,
    pub path: &'a str,
    pub lines: &'a RangeInclusive<u32>,
    /// The id of the version the view drew, when the view knows it.
    pub shown_id: Option<Oid>,
}

impl ShownLines<'_> {
    /// The version holding the lines, with every version below it, or why its
    /// lines have no origin Trunk can name.
    ///
    /// # Errors
    ///
    /// Returns `invalid_range` for lines that are no range, `invalid_path` for a
    /// path inside Git's own directory, `version_changed` when the file differs from
    /// the version the view drew or the lines run past its end, and the git or file
    /// system error when the side cannot be read.
    pub fn version(&self, dir: &Path) -> Result<Result<Version, Refusal>, TrunkError> {
        let repo = self.open(dir)?;
        let version = match version_of(&repo, self.shown, self.path)? {
            Ok(version) => version,
            Err(refusal) => return Ok(Err(refusal)),
        };
        self.check(&version)?;
        Ok(Ok(version))
    }

    /// The working tree's file, read once, as its bytes and the version
    /// [`Self::version`] gives for it, checked as that checks it.
    ///
    /// # Errors
    ///
    /// Returns what [`Self::version`] returns.
    pub fn working_tree_read(
        &self,
        dir: &Path,
    ) -> Result<Result<WorkingTreeRead, Refusal>, TrunkError> {
        let repo = self.open(dir)?;
        let read = match working_tree_read(&repo, self.path)? {
            Ok(read) => read,
            Err(refusal) => return Ok(Err(refusal)),
        };
        self.check(&read.version)?;
        Ok(Ok(read))
    }

    fn open(&self, dir: &Path) -> Result<git2::Repository, TrunkError> {
        let (first, last) = (*self.lines.start(), *self.lines.end());
        if first == 0 || first > last {
            return Err(TrunkError::new(
                "invalid_range",
                format!("Lines {first} to {last} are no range of lines."),
            ));
        }
        refuse_git_dir(self.path.as_bytes())?;
        Ok(git2::Repository::open(dir)?)
    }

    /// Refuses `version` where it is not the version the view drew, or the lines run
    /// past its end.
    fn check(&self, version: &Version) -> Result<(), TrunkError> {
        if let Some(id) = self.shown_id
            && id != version.id()?
        {
            return Err(version_changed(self.path));
        }
        if *self.lines.end() > version.line_count() {
            return Err(version_changed(self.path));
        }
        Ok(())
    }
}

/// Refuses a path inside Git's own directory, which no view shows as a file.
///
/// # Errors
///
/// Returns `invalid_path` when a component of `path` is `.git`, in any case, with
/// either slash between components.
pub fn refuse_git_dir(path: &[u8]) -> Result<(), TrunkError> {
    if path
        .split(|byte| matches!(byte, b'/' | b'\\'))
        .any(|part| part.eq_ignore_ascii_case(b".git"))
    {
        return Err(TrunkError::new(
            "invalid_path",
            format!(
                "{} is inside Git's own directory.",
                trunk_git::repository::display_git_path(path).0
            ),
        ));
    }
    Ok(())
}

/// The error for a press or credit on text of `path` the view did not draw.
pub(crate) fn version_changed(path: &str) -> TrunkError {
    TrunkError::new(
        "version_changed",
        format!("{path} changed since the view drew it."),
    )
}

/// Credits `origins`, the origins of `query`'s lines, blaming each history start
/// that holds some of them once.
///
/// # Errors
///
/// Returns what [`blame`] returns, and `blame_output` when git blames no line the
/// start holds.
pub async fn credit(
    dir: &Path,
    query: &CreditQuery,
    origins: Vec<LineOrigin>,
) -> Result<LineCredits, TrunkError> {
    let mut held: BTreeMap<(Oid, String), BTreeSet<u32>> = BTreeMap::new();
    for origin in &origins {
        if let LineOrigin::Held { commit, path, line } = origin {
            held.entry((*commit, path.clone()))
                .or_default()
                .insert(*line);
        }
    }

    let mut answers = BTreeMap::new();
    let mut commits = BTreeMap::new();
    for ((commit, path), lines) in held {
        let blamed = blame(
            dir,
            &BlameQuery {
                commit,
                path: path.as_bytes(),
                lines: ranges(&lines),
                ignore_lists: query.ignore_lists,
                detection: query.detection,
            },
        )
        .await?;
        let Blame {
            runs,
            commits: credited,
        } = blamed;
        commits.extend(credited);
        answers.insert((commit, path), runs);
    }

    let mut runs: Vec<CreditRun> = Vec::new();
    for (line, origin) in (*query.lines.start()..).zip(origins) {
        let source = match origin {
            LineOrigin::Written(change) => RunSource::Uncommitted { change },
            LineOrigin::Held {
                commit,
                path,
                line: held,
            } => {
                let blamed = answers.get(&(commit, path)).map_or(&[][..], Vec::as_slice);
                answer_for(blamed, held).ok_or_else(|| {
                    TrunkError::new(
                        "blame_output",
                        format!("git blamed no line {held} at {}", &commit.to_string()[..7]),
                    )
                })??
            }
        };
        push(&mut runs, line, source);
    }

    Ok(LineCredits::Credited { runs, commits })
}

/// The commit git credits with line `held` of the start it blamed, or `None` when
/// no run covers it.
fn answer_for(runs: &[crate::blame::BlameRun], held: u32) -> Option<Result<RunSource, TrunkError>> {
    let run = runs
        .iter()
        .find(|run| run.line <= held && held < run.line + run.count)?;
    let offset = held - run.line;
    let Some(commit) = run.commit.clone() else {
        return Some(Err(TrunkError::new(
            "blame_output",
            "git credited a committed line to no commit",
        )));
    };

    Some(Ok(RunSource::Committed {
        commit,
        source_path: run.source_path.clone(),
        source_path_bytes: run.source_path_bytes.clone(),
        source_line: run.source_line + offset,
        credit: run.credit,
        before: run.before.clone(),
    }))
}

/// Adds shown `line`, written by `source`, to the run before it where the two
/// stood together in their source.
fn push(runs: &mut Vec<CreditRun>, line: u32, source: RunSource) {
    if let Some(last) = runs.last_mut()
        && last.line + last.count == line
        && continues(&last.source, last.count, &source)
    {
        last.count += 1;
        return;
    }
    runs.push(CreditRun {
        line,
        count: 1,
        source,
    });
}

fn continues(run: &RunSource, count: u32, next: &RunSource) -> bool {
    match (run, next) {
        (
            RunSource::Committed {
                commit,
                source_path,
                source_path_bytes,
                source_line,
                credit,
                before,
            },
            RunSource::Committed {
                commit: next_commit,
                source_path: next_path,
                source_path_bytes: next_bytes,
                source_line: next_line,
                credit: next_credit,
                before: next_before,
            },
        ) => {
            commit == next_commit
                && source_path == next_path
                && source_path_bytes == next_bytes
                && source_line + count == *next_line
                && credit == next_credit
                && before == next_before
        }
        (
            RunSource::Uncommitted { change },
            RunSource::Uncommitted {
                change: next_change,
            },
        ) => change == next_change,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use git2::{Repository, Signature, Time};
    use trunk_git::test_repo::{commit_files_as, fixture, head_commit, stage, stage_move};

    fn by(name: &str, seconds: i64) -> Signature<'static> {
        Signature::new(
            name,
            &format!("{name}@example.invalid"),
            &Time::new(seconds, 0),
        )
        .unwrap()
    }

    fn query(shown: ShownFile, path: &str, lines: RangeInclusive<u32>) -> CreditQuery {
        CreditQuery {
            shown,
            path: path.to_owned(),
            lines,
            shown_id: None,
            origin: OriginOptions {
                ignore_whitespace: false,
            },
            ignore_lists: IgnoreLists {
                configured: true,
                root: false,
            },
            detection: Detection {
                ignore_whitespace: false,
                moves: false,
                copies: false,
            },
        }
    }

    async fn credits(dir: &Path, query: &CreditQuery) -> Result<LineCredits, TrunkError> {
        match origins_of(dir, query)? {
            Ok(origins) => credit(dir, query, origins).await,
            Err(reason) => Ok(LineCredits::Refused { reason }),
        }
    }

    /// Each run's lines with its author's name, or the change that wrote them.
    fn authors(credits: &LineCredits) -> Vec<(u32, u32, String)> {
        let LineCredits::Credited { runs, commits } = credits else {
            panic!("refused: {credits:?}");
        };
        runs.iter()
            .map(|run| {
                let who = match &run.source {
                    RunSource::Committed { commit, .. } => commits[commit].author_name.clone(),
                    RunSource::Uncommitted { change } => format!("{change:?}"),
                };
                (run.line, run.count, who)
            })
            .collect()
    }

    fn mia_then_leo(repo: &Repository) {
        commit_files_as(
            repo,
            &[("a.txt", Some("one\ntwo\n"))],
            &by("Mia", 100),
            "One",
        );
        commit_files_as(
            repo,
            &[("a.txt", Some("one\ntwo\nthree\n"))],
            &by("Leo", 200),
            "Three",
        );
    }

    #[tokio::test]
    async fn credits_each_line_at_head_to_the_commit_that_wrote_it() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);

        let credits = credits(dir.path(), &query(ShownFile::Head, "a.txt", 1..=3))
            .await
            .unwrap();

        assert_eq!(
            authors(&credits),
            [(1, 2, "Mia".to_owned()), (3, 1, "Leo".to_owned())]
        );
    }

    #[tokio::test]
    async fn credits_only_the_asked_lines() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);

        let credits = credits(dir.path(), &query(ShownFile::Head, "a.txt", 2..=3))
            .await
            .unwrap();

        assert_eq!(
            authors(&credits),
            [(2, 1, "Mia".to_owned()), (3, 1, "Leo".to_owned())]
        );
    }

    #[tokio::test]
    async fn a_staged_line_reads_staged_and_the_lines_around_it_keep_their_commit() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        stage(&repo, &[("a.txt", "one\nnew\ntwo\nthree\n")]);

        let credits = credits(dir.path(), &query(ShownFile::Index, "a.txt", 1..=4))
            .await
            .unwrap();

        assert_eq!(
            authors(&credits),
            [
                (1, 1, "Mia".to_owned()),
                (2, 1, "Staged".to_owned()),
                (3, 1, "Mia".to_owned()),
                (4, 1, "Leo".to_owned()),
            ]
        );
    }

    #[tokio::test]
    async fn a_working_tree_edit_reads_unstaged_over_a_staged_one() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        stage(&repo, &[("a.txt", "one\nstaged\nthree\n")]);
        std::fs::write(dir.path().join("a.txt"), "one\nstaged\nthree\nmine\n").unwrap();

        let credits = credits(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 1..=4))
            .await
            .unwrap();

        assert_eq!(
            authors(&credits),
            [
                (1, 1, "Mia".to_owned()),
                (2, 1, "Staged".to_owned()),
                (3, 1, "Leo".to_owned()),
                (4, 1, "Unstaged".to_owned()),
            ]
        );
    }

    #[tokio::test]
    async fn a_staged_rename_keeps_the_credit_at_the_old_path() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        stage_move(&repo, "a.txt", "b.txt");

        let credits = credits(dir.path(), &query(ShownFile::Index, "b.txt", 1..=3))
            .await
            .unwrap();

        let LineCredits::Credited { runs, .. } = &credits else {
            panic!("refused: {credits:?}");
        };
        assert!(runs.iter().all(|run| matches!(
            &run.source,
            RunSource::Committed { source_path, .. } if source_path == "a.txt"
        )));
        assert_eq!(
            authors(&credits),
            [(1, 2, "Mia".to_owned()), (3, 1, "Leo".to_owned())]
        );
    }

    #[tokio::test]
    async fn every_line_staged_before_the_first_commit_reads_staged() {
        let (dir, repo) = fixture();
        stage(&repo, &[("a.txt", "one\ntwo\n")]);

        let credits = credits(dir.path(), &query(ShownFile::Index, "a.txt", 1..=2))
            .await
            .unwrap();

        assert_eq!(authors(&credits), [(1, 2, "Staged".to_owned())]);
    }

    #[tokio::test]
    async fn a_binary_file_is_refused_with_its_reason() {
        let (dir, repo) = fixture();
        commit_files_as(&repo, &[("a.bin", Some("a\0b\n"))], &by("Mia", 100), "Bin");

        let credits = credits(dir.path(), &query(ShownFile::Head, "a.bin", 1..=1))
            .await
            .unwrap();

        assert_eq!(
            credits,
            LineCredits::Refused {
                reason: Refusal::Binary
            }
        );
    }

    #[tokio::test]
    async fn a_file_other_than_the_one_the_view_drew_is_refused() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let mut asked = query(ShownFile::WorkingTree, "a.txt", 1..=1);
        asked.shown_id = Some(Oid::hash_object(git2::ObjectType::Blob, b"one\ntwo\n").unwrap());

        let error = credits(dir.path(), &asked).await.unwrap_err();

        assert_eq!(error.code, "version_changed");
    }

    #[tokio::test]
    async fn the_file_the_view_drew_is_credited() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let mut asked = query(ShownFile::WorkingTree, "a.txt", 1..=1);
        asked.shown_id =
            Some(Oid::hash_object(git2::ObjectType::Blob, b"one\ntwo\nthree\n").unwrap());

        let credits = credits(dir.path(), &asked).await.unwrap();

        assert_eq!(authors(&credits), [(1, 1, "Mia".to_owned())]);
    }

    #[tokio::test]
    async fn lines_past_the_end_of_the_file_are_refused_as_a_changed_version() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);

        let error = credits(dir.path(), &query(ShownFile::Head, "a.txt", 3..=4))
            .await
            .unwrap_err();

        assert_eq!(error.code, "version_changed");
    }

    #[tokio::test]
    async fn a_commit_side_credits_the_commit_it_shows() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let leo = head_commit(&repo);
        commit_files_as(&repo, &[("a.txt", Some("zero\n"))], &by("Ann", 300), "Zero");

        let credits = credits(dir.path(), &query(ShownFile::Commit(leo), "a.txt", 1..=3))
            .await
            .unwrap();

        assert_eq!(
            authors(&credits),
            [(1, 2, "Mia".to_owned()), (3, 1, "Leo".to_owned())]
        );
    }

    #[test]
    fn a_stash_shows_as_a_stash_whatever_the_store_says() {
        let (dir, mut repo) = fixture();
        mia_then_leo(&repo);
        std::fs::write(dir.path().join("a.txt"), "mine\n").unwrap();
        let stash = repo.stash_save(&by("Mia", 300), "wip", None).unwrap();

        let shown = shown_commit(dir.path(), stash, Provenance::Minted).unwrap();

        assert_eq!(shown, ShownFile::Stash(stash));
    }

    #[test]
    fn a_minted_commit_shows_as_a_snapshot() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let head = head_commit(&repo);

        let shown = shown_commit(dir.path(), head, Provenance::Minted).unwrap();

        assert_eq!(shown, ShownFile::Snapshot(head));
    }

    #[test]
    fn a_commit_the_store_never_recorded_shows_as_a_commit() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let head = head_commit(&repo);

        let shown = shown_commit(dir.path(), head, Provenance::Unrecorded).unwrap();

        assert_eq!(shown, ShownFile::Commit(head));
    }

    #[test]
    fn each_side_names_the_file_it_shows() {
        assert_eq!(
            side_of(&RevSpec::Head).unwrap(),
            Side::Shown(ShownFile::Head)
        );
        assert_eq!(
            side_of(&RevSpec::Index).unwrap(),
            Side::Shown(ShownFile::Index)
        );
        assert_eq!(
            side_of(&RevSpec::WorkingTree).unwrap(),
            Side::Shown(ShownFile::WorkingTree)
        );
        let oid = "1111111111111111111111111111111111111111";
        assert_eq!(
            side_of(&RevSpec::Commit {
                oid: oid.to_owned()
            })
            .unwrap(),
            Side::Commit(Oid::from_str(oid).unwrap())
        );
    }

    #[test]
    fn a_side_that_shows_no_file_is_refused() {
        assert_eq!(side_of(&RevSpec::Empty).unwrap_err().code, "blame_rev");
    }

    #[test]
    fn a_commit_that_is_no_object_id_is_refused() {
        let side = RevSpec::Commit {
            oid: "HEAD~1".to_owned(),
        };

        assert_eq!(side_of(&side).unwrap_err().code, "invalid_oid");
    }

    #[test]
    fn presses_on_one_repository_share_a_turn_and_other_repositories_do_not() {
        let one = press_turn(Path::new("/repos/one"));

        assert!(Arc::ptr_eq(&one, &press_turn(Path::new("/repos/one"))));
        assert!(!Arc::ptr_eq(&one, &press_turn(Path::new("/repos/two"))));
    }

    #[tokio::test]
    async fn a_path_inside_gits_own_directory_is_refused() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);

        let error = credits(
            dir.path(),
            &query(ShownFile::WorkingTree, ".git/config", 1..=1),
        )
        .await
        .unwrap_err();

        assert_eq!(error.code, "invalid_path");
    }

    #[tokio::test]
    async fn lines_that_are_no_range_are_refused() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);

        for (first, last) in [(0, 1), (3, 2)] {
            let error = credits(dir.path(), &query(ShownFile::Head, "a.txt", first..=last))
                .await
                .unwrap_err();

            assert_eq!(error.code, "invalid_range");
        }
    }

    #[test]
    fn credits_reach_the_window_tagged_by_status_and_kind() {
        let credits = LineCredits::Credited {
            runs: vec![
                CreditRun {
                    line: 1,
                    count: 2,
                    source: RunSource::Committed {
                        commit: "c".to_owned(),
                        source_path: "a.txt".to_owned(),
                        source_path_bytes: None,
                        source_line: 4,
                        credit: Credit::Changed,
                        before: None,
                    },
                },
                CreditRun {
                    line: 3,
                    count: 1,
                    source: RunSource::Uncommitted {
                        change: UncommittedChange::KeptByReview,
                    },
                },
            ],
            commits: BTreeMap::new(),
        };

        assert_eq!(
            serde_json::to_value(&credits).unwrap(),
            serde_json::json!({
                "status": "credited",
                "runs": [
                    {
                        "line": 1,
                        "count": 2,
                        "kind": "committed",
                        "commit": "c",
                        "source_path": "a.txt",
                        "source_line": 4,
                        "credit": "changed",
                    },
                    { "line": 3, "count": 1, "kind": "uncommitted", "change": "keptByReview" },
                ],
                "commits": {},
            })
        );
        assert_eq!(
            serde_json::to_value(LineCredits::Refused {
                reason: Refusal::IdentCleanedDifferently
            })
            .unwrap(),
            serde_json::json!({ "status": "refused", "reason": "identCleanedDifferently" })
        );
    }
}
