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
        ignore_lists: IgnoreLists::Applied,
        detection: Detection {
            ignore_whitespace: false,
            moves: false,
            copies: false,
        },
    }
}

async fn credits(dir: &Path, query: &CreditQuery) -> Result<LineCredits, TrunkError> {
    match origins_of(dir, query)? {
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

    assert_eq!(error.code, Code::VersionChanged);
}

#[tokio::test]
async fn the_file_the_view_drew_is_credited() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let mut asked = query(ShownFile::WorkingTree, "a.txt", 1..=1);
    asked.shown_id = Some(Oid::hash_object(git2::ObjectType::Blob, b"one\ntwo\nthree\n").unwrap());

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

    assert_eq!(error.code, Code::VersionChanged);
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
    assert_eq!(side_of(&RevSpec::Empty).unwrap_err().code, Code::BlameRev);
}

#[test]
fn a_commit_that_is_no_object_id_is_refused() {
    let side = RevSpec::Commit {
        oid: "HEAD~1".to_owned(),
    };

    assert_eq!(side_of(&side).unwrap_err().code, Code::InvalidOid);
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

    assert_eq!(error.code, Code::InvalidPath);
}

#[tokio::test]
async fn lines_that_are_no_range_are_refused() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);

    for (first, last) in [(0, 1), (3, 2)] {
        let error = credits(dir.path(), &query(ShownFile::Head, "a.txt", first..=last))
            .await
            .unwrap_err();

        assert_eq!(error.code, Code::InvalidRange);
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
