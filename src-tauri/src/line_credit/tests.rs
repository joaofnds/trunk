use super::*;
use git2::{Repository, Signature, Time};
use std::ops::RangeInclusive;
use trunk_git::line_origin::OriginOptions;
use trunk_git::shown_file::ShownFile;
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
        shown: ShownLines {
            shown,
            path: path.to_owned(),
            lines,
            shown_id: None,
            origin: OriginOptions {
                ignore_whitespace: false,
            },
        },
        ignore_lists: IgnoreLists::Applied,
        detection: Detection {
            ignore_whitespace: false,
            moves: false,
            copies: false,
        },
    }
}

async fn credits(dir: &Path, query: &CreditQuery) -> Result<LineCredits, TrunkError> {
    match query.shown.origins(dir)? {
        Ok(origins) => credit(&RememberedBlames::default(), dir, query, origins).await,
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
                RunSource::Committed(lines) => commits[&lines.commit].author_name.clone(),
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
        RunSource::Committed(lines) if lines.source_path == "a.txt"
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
fn credits_reach_the_window_tagged_by_status_and_kind() {
    const COMMIT: &str = "c0ffee0000000000000000000000000000000000";
    let credits = LineCredits::Credited {
        runs: vec![
            CreditRun {
                line: 1,
                count: 2,
                source: RunSource::Committed(CommittedLines {
                    commit: COMMIT.parse().unwrap(),
                    source_path: "a.txt".to_owned(),
                    source_path_bytes: None,
                    source_line: 4,
                    credit: Credit::Changed,
                    before: None,
                }),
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
                    "commit": COMMIT,
                    "source_path": "a.txt",
                    "source_line": 4,
                    "credit": "changed",
                },
                { "line": 3, "count": 1, "kind": "uncommitted", "change": "keptByReview" },
            ],
            "commits": {},
        })
    );
}

#[test]
fn a_refusal_reaches_the_window_tagged_by_status() {
    let refused = LineCredits::Refused {
        reason: Refusal::IdentCleanedDifferently,
    };

    assert_eq!(
        serde_json::to_value(refused).unwrap(),
        serde_json::json!({ "status": "refused", "reason": "identCleanedDifferently" })
    );
}
