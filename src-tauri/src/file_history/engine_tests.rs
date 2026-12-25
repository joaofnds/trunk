use std::fmt::Write as _;

use super::*;
use git2::Repository;
#[cfg(unix)]
use trunk_git::test_repo::signed_head_shown_in_log;
use trunk_git::test_repo::{by, commit_files_as, fixture, head_commit};

async fn history_at_head(dir: &Path, path: &str) -> FileHistory {
    let query = FileHistoryQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        since: None,
        page: Page { skip: 0, limit: 50 },
    };

    file_history(dir, &query).await.unwrap()
}

async fn history_result(dir: &Path, path: &str) -> Result<FileHistory, TrunkError> {
    let query = FileHistoryQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        since: None,
        page: Page { skip: 0, limit: 50 },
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
async fn a_commit_that_carries_no_date_reads_as_time_zero() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\n"))],
        &by("Mia", 100),
        "Retry",
    );
    let dated = repo.find_commit(head_commit(&repo)).unwrap();
    let undated = format!(
        "tree {}\nauthor Mia <mia@example.invalid>\ncommitter Mia <mia@example.invalid>\n\nRetry\n",
        dated.tree_id()
    );
    let undated = repo
        .odb()
        .unwrap()
        .write(git2::ObjectType::Commit, undated.as_bytes())
        .unwrap();
    repo.head()
        .unwrap()
        .set_target(undated, "drop the date")
        .unwrap();

    let history = history_at_head(dir.path(), "retry.ts").await;

    let times: Vec<(i64, i64)> = history
        .changes
        .iter()
        .map(|change| (change.author_timestamp, change.committer_timestamp))
        .collect();
    assert_eq!(times, [(0, 0)]);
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
    let clone = crate::boundary::testing::blobless_clone(source.path());
    // The checkout fetched the file as it stands, so only the renamed-from text
    // is missing, which git names while comparing the two.
    let older = crate::boundary::testing::missing_blob(clone.path(), "HEAD~1:retry.ts");
    let repo = Repository::open(clone.path()).unwrap();

    let error = history_result(clone.path(), "wait.ts").await.unwrap_err();

    assert_eq!(error.code, Code::NotDownloaded);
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
                &Change::Renamed(CameFrom {
                    old_path: "retry.ts".to_owned(),
                    old_path_bytes: None,
                    edited: false,
                })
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
        Change::Renamed(CameFrom { edited: true, .. })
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
        start: HistoryStart::new(shown, "retry.ts"),
        since: None,
        page: Page { skip: 0, limit: 50 },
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
        start: HistoryStart::new(head_commit(&repo), "retry.ts"),
        since: None,
        page: Page { skip, limit: 2 },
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
        start: HistoryStart::new(head_commit(&repo), "retry.ts"),
        since: None,
        page: Page { skip: 2, limit: 2 },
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
        start: HistoryStart::new(signed, "retry.ts"),
        since: None,
        page: Page { skip: 0, limit: 50 },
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
