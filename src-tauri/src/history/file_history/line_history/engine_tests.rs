use super::*;
use crate::history::file_history::Change;
use git2::Repository;
use std::ops::RangeInclusive;
use trunk_git::error::Code;
#[cfg(unix)]
use trunk_git::test_repo::signed_head_shown_in_log;
use trunk_git::test_repo::{by, commit_files_as, fixture, head_commit};

async fn history_at_head(dir: &Path, path: &str, lines: RangeInclusive<u32>) -> LineHistory {
    history_at_head_result(dir, path, lines).await.unwrap()
}

async fn history_at_head_result(
    dir: &Path,
    path: &str,
    lines: RangeInclusive<u32>,
) -> Result<LineHistory, TrunkError> {
    let query = LineHistoryQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        lines: lines.try_into().unwrap(),
        page: Page { skip: 0, limit: 50 },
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

    let history = history_at_head(dir.path(), "retry.ts", 2..=2).await;

    assert_eq!(
        events(&history),
        [
            ("Adam", "Wait longer", &Change::Edited),
            ("Mia", "Retry", &Change::Added),
        ]
    );
    assert!(!history.more);
}

fn followed(number: u32, text: &str, written: u32) -> FollowedLines {
    FollowedLines {
        number,
        text: text.to_owned(),
        written,
    }
}

#[tokio::test]
async fn a_change_holds_the_first_line_it_wrote_and_how_many_it_wrote() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("base\nmin\nmax\nend\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", Some("base\nMIN\nMAX\nend\n"))],
        &by("Adam", 200),
        "Wait longer",
    );

    let history = history_at_head(dir.path(), "retry.ts", 1..=4).await;

    assert_eq!(history.changes[0].lines, Some(followed(2, "MIN", 2)));
}

#[tokio::test]
async fn a_change_that_only_removed_lines_holds_the_first_it_left() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("base\nmin\nmax\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", Some("base\nmax\n"))],
        &by("Adam", 200),
        "Never wait less",
    );

    let history = history_at_head(dir.path(), "retry.ts", 1..=2).await;

    assert_eq!(history.changes[0].lines, Some(followed(1, "base", 0)));
}

fn paths(history: &LineHistory) -> Vec<&str> {
    history
        .changes
        .iter()
        .map(|change| change.file.path.text.as_str())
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

    let history = history_at_head(dir.path(), "retry.ts", 6..=6).await;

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

    let history = history_at_head(dir.path(), "retry.ts", 6..=6).await;

    assert_eq!(
        events(&history)[0],
        (
            "Leo",
            "Move and shout",
            &Change::Renamed(CameFrom {
                old_path: "backoff.ts".to_owned(),
                old_path_bytes: None,
                edited: true,
            })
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
        start: HistoryStart::new(head_commit(&repo), "retry.ts"),
        lines: (1..=1).try_into().unwrap(),
        page: Page { skip, limit: 2 },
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

    let history = history_at_head(dir.path(), "retry.ts", 1..=1).await;

    assert_eq!(paths(&history), ["retry.ts"]);
}

#[tokio::test]
async fn a_user_whose_patches_leave_blank_lines_bare_still_gets_the_history() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\n\nb\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\n\nB\n"))],
        &by("Leo", 200),
        "Shout",
    );
    repo.config()
        .unwrap()
        .set_bool("diff.suppressBlankEmpty", true)
        .unwrap();

    let history = history_at_head(dir.path(), "retry.ts", 1..=3).await;

    assert_eq!(paths(&history), ["retry.ts", "retry.ts"]);
}

#[tokio::test]
async fn a_user_who_turns_rename_detection_off_still_gets_the_changes_before_a_rename() {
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
    repo.config()
        .unwrap()
        .set_bool("diff.renames", false)
        .unwrap();

    let history = history_at_head(dir.path(), "retry.ts", 6..=6).await;

    assert_eq!(paths(&history), ["retry.ts", "backoff.ts"]);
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

    let history = history_at_head(dir.path(), "my retry.ts", 1..=1).await;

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

    let history = history_at_head(dir.path(), "we\"ird.ts", 1..=1).await;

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
        start: HistoryStart::new(head_commit(&repo), "retry.ts"),
        lines: (5..=6).try_into().unwrap(),
        page: Page { skip: 0, limit: 50 },
    };

    let error = line_history(dir.path(), &query).await.unwrap_err();

    assert_eq!(error.code, Code::FileHistoryError);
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
        .get_name("retry.ts")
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
        start: HistoryStart::new(head_commit(&repo), "retry.ts"),
        lines: (3..=3).try_into().unwrap(),
        page: Page { skip: 0, limit: 50 },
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
    let history = history_at_head(dir.path(), "retry.ts", 1..=2).await;

    assert_eq!(history.changes[0].lines, Some(followed(2, "B", 1)));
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
    let clone = crate::history::git::testing::blobless_clone(source.path());
    // The checkout fetched HEAD's file, so only the older text is missing.
    let blob = crate::history::git::testing::missing_blob(clone.path(), "HEAD~1:retry.ts");

    let error = history_at_head_result(clone.path(), "retry.ts", 1..=1)
        .await
        .unwrap_err();

    assert_eq!(error.code, Code::NotDownloaded, "{}", error.message);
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
        start: HistoryStart::new(signed_head_shown_in_log(&repo), "retry.ts"),
        lines: (1..=1).try_into().unwrap(),
        page: Page { skip: 0, limit: 50 },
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
