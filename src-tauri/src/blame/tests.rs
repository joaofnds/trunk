use super::*;
use git2::{Repository, Signature, Time};
use trunk_git::test_repo::{commit_files_as, fixture, head_commit};

fn by(name: &str, seconds: i64) -> Signature<'static> {
    Signature::new(
        name,
        &format!("{name}@example.invalid"),
        &Time::new(seconds, 0),
    )
    .unwrap()
}

const PLAIN: Detection = Detection {
    ignore_whitespace: false,
    moves: false,
    copies: false,
};

/// Blames `path` at HEAD of the repository in `dir`, opened here so the future
/// holds no borrowed repository across the wait.
async fn blame_at_head(dir: &Path, path: &str, lines: RangeInclusive<u32>) -> Blame {
    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        lines: vec![lines],
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    };

    blame(dir, &query).await.unwrap()
}

/// Commits Mia's `retry.ts`, then Leo's commit that only strips the trailing
/// spaces from its second line, and returns Leo's.
fn reformatted(repo: &Repository) -> git2::Oid {
    commit_files_as(
        repo,
        &[("retry.ts", Some("a\nb  \nc\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        repo,
        &[("retry.ts", Some("a\nb\nc\n"))],
        &by("Leo", 200),
        "Format",
    );

    head_commit(repo)
}

/// Writes the list at `name` in the working tree of `dir`, naming `commit`.
fn list(dir: &Path, name: &str, commit: git2::Oid) {
    std::fs::write(dir.join(name), format!("{commit}\n")).unwrap();
}

fn configure_list(repo: &Repository, name: &str) {
    repo.config()
        .unwrap()
        .set_str("blame.ignoreRevsFile", name)
        .unwrap();
}

/// Blames the second line of `retry.ts` at HEAD of the repository in `dir`,
/// with the repository's ignore lists or without them.
async fn blame_line_two(dir: &Path, ignore_lists: IgnoreLists) -> Result<Blame, TrunkError> {
    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), "retry.ts"),
        lines: std::iter::once(2..=2).collect(),
        ignore_lists,
        detection: PLAIN,
    };

    blame(dir, &query).await
}

fn authors(blame: &Blame) -> Vec<(u32, u32, &str)> {
    blame
        .runs
        .iter()
        .map(|run| {
            (
                run.line,
                run.count,
                blame.commits[&run.commit].author_name.as_str(),
            )
        })
        .collect()
}

/// Blames `path` at HEAD of the repository in `dir`, looking past the changes
/// `detection` names.
async fn blame_detecting(
    dir: &Path,
    path: &str,
    lines: RangeInclusive<u32>,
    detection: Detection,
) -> Blame {
    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        lines: vec![lines],
        ignore_lists: IgnoreLists::Applied,
        detection,
    };

    blame(dir, &query).await.unwrap()
}

#[tokio::test]
async fn a_reindented_line_is_credited_to_its_author_where_whitespace_is_ignored() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("if (done) {\nreturn;\n}\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", Some("if (done) {\n    return;\n}\n"))],
        &by("Leo", 200),
        "Indent",
    );
    let detection = Detection {
        ignore_whitespace: true,
        ..PLAIN
    };

    let blame = blame_detecting(dir.path(), "retry.ts", 2..=2, detection).await;

    assert_eq!(authors(&blame), [(2, 1, "Mia")]);
}

#[tokio::test]
async fn a_line_moved_within_its_file_is_credited_to_its_author_where_moves_are_detected() {
    let (dir, repo) = fixture();
    let moved = "const attempts = computeRetryAttempts(configuration);\n";
    commit_files_as(
        &repo,
        &[("retry.ts", Some(&format!("{moved}a\nb\nc\n")))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", Some(&format!("a\nb\nc\n{moved}")))],
        &by("Leo", 200),
        "Move",
    );
    let detection = Detection {
        moves: true,
        ..PLAIN
    };

    let blame = blame_detecting(dir.path(), "retry.ts", 4..=4, detection).await;

    assert_eq!(authors(&blame), [(4, 1, "Mia")]);
}

#[tokio::test]
async fn a_line_moved_from_another_file_names_that_file_where_copies_are_detected() {
    let (dir, repo) = fixture();
    let helper = "export function backOff(attempt: number): number {\n  return Math.min(30_000, 2 ** attempt * 100);\n}\n";
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\n")), ("backoff.ts", Some(helper))],
        &by("Mia", 100),
        "Back off",
    );
    commit_files_as(
        &repo,
        &[
            ("retry.ts", Some(&format!("a\n{helper}"))),
            ("backoff.ts", None),
        ],
        &by("Leo", 200),
        "Inline the back-off",
    );
    let detection = Detection {
        copies: true,
        ..PLAIN
    };

    let blame = blame_detecting(dir.path(), "retry.ts", 2..=4, detection).await;

    assert_eq!(authors(&blame), [(2, 3, "Mia")]);
    assert_eq!(blame.runs[0].source_path, "backoff.ts");
}

#[tokio::test]
async fn each_line_is_credited_to_the_commit_that_last_changed_it() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\nb\nc\nd\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\nB\nC\nd\n"))],
        &by("Leo", 200),
        "Wait",
    );

    let blame = blame_at_head(dir.path(), "retry.ts", 1..=4).await;

    assert_eq!(
        authors(&blame),
        [(1, 1, "Mia"), (2, 2, "Leo"), (4, 1, "Mia")]
    );
    let leo = &blame.commits[&blame.runs[1].commit];
    assert_eq!((leo.summary.as_str(), leo.author_timestamp), ("Wait", 200));
}

#[tokio::test]
async fn only_the_asked_lines_are_blamed() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\nb\nc\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\nB\nc\n"))],
        &by("Leo", 200),
        "Wait",
    );

    let blame = blame_at_head(dir.path(), "retry.ts", 2..=2).await;

    assert_eq!(authors(&blame), [(2, 1, "Leo")]);
    assert_eq!(blame.commits.len(), 1);
}

#[tokio::test]
async fn a_line_older_than_a_rename_names_the_path_it_stood_at() {
    let (dir, repo) = fixture();
    let before = "one\ntwo\nthree\nfour\nfive\nsix\n";
    let after = "one\ntwo\nthree\nfour\nfive\nSIX\n";
    commit_files_as(
        &repo,
        &[("retry.ts", Some(before))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        &repo,
        &[("retry.ts", None), ("backoff.ts", Some(after))],
        &by("Leo", 200),
        "Rename",
    );

    let blame = blame_at_head(dir.path(), "backoff.ts", 1..=1).await;

    assert_eq!(authors(&blame), [(1, 1, "Mia")]);
    assert_eq!(blame.runs[0].source_path, "retry.ts");
}

#[tokio::test]
async fn a_line_names_the_file_as_it_stood_before_the_commit_that_changed_it() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\nb\n"))],
        &by("Mia", 100),
        "Retry",
    );
    let first = head_commit(&repo);
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\nB\n"))],
        &by("Leo", 200),
        "Wait",
    );

    let blame = blame_at_head(dir.path(), "retry.ts", 2..=2).await;

    assert_eq!(
        blame.runs[0].before,
        Some(FileAtCommit {
            commit: first.into(),
            path: "retry.ts".to_owned(),
            path_bytes: None,
        })
    );
}

#[tokio::test]
async fn a_line_changed_in_a_rename_names_the_old_path_before_it() {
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

    let blame = blame_at_head(dir.path(), "backoff.ts", 6..=6).await;

    assert_eq!(blame.runs[0].before.as_ref().unwrap().path, "retry.ts");
}

#[tokio::test]
async fn a_line_the_first_commit_wrote_names_nothing_before_it() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\n"))],
        &by("Mia", 100),
        "Retry",
    );

    let blame = blame_at_head(dir.path(), "retry.ts", 1..=1).await;

    assert_eq!(blame.runs[0].before, None);
}

#[tokio::test]
async fn a_commit_the_repository_ignores_passes_its_credit_back() {
    let (dir, repo) = fixture();
    list(dir.path(), "ignored-revs", reformatted(&repo));
    configure_list(&repo, "ignored-revs");

    let blame = blame_line_two(dir.path(), IgnoreLists::Applied)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Mia")]);
    assert_eq!(blame.runs[0].credit, Credit::PassedOverIgnored);
}

#[tokio::test]
async fn a_root_list_no_configuration_names_passes_credit_back() {
    let (dir, repo) = fixture();
    list(dir.path(), ROOT_LIST, reformatted(&repo));

    let blame = blame_line_two(dir.path(), IgnoreLists::Applied)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Mia")]);
    assert_eq!(blame.runs[0].credit, Credit::PassedOverIgnored);
}

#[tokio::test]
async fn a_root_list_the_configuration_names_too_passes_credit_back() {
    let (dir, repo) = fixture();
    list(dir.path(), ROOT_LIST, reformatted(&repo));
    configure_list(&repo, ROOT_LIST);

    let blame = blame_line_two(dir.path(), IgnoreLists::Applied)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Mia")]);
}

#[tokio::test]
async fn a_repository_with_no_list_credits_the_commit_that_reformatted() {
    let (dir, repo) = fixture();
    reformatted(&repo);

    let blame = blame_line_two(dir.path(), IgnoreLists::Applied)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Leo")]);
}

#[tokio::test]
async fn an_empty_configured_value_leaves_the_root_list_applied() {
    let (dir, repo) = fixture();
    list(dir.path(), ROOT_LIST, reformatted(&repo));
    configure_list(&repo, "");

    let blame = blame_line_two(dir.path(), IgnoreLists::Applied)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Mia")]);
}

#[tokio::test]
async fn leaving_the_lists_out_credits_the_commit_the_configured_one_names() {
    let (dir, repo) = fixture();
    list(dir.path(), "ignored-revs", reformatted(&repo));
    configure_list(&repo, "ignored-revs");

    let blame = blame_line_two(dir.path(), IgnoreLists::LeftOut)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Leo")]);
}

#[tokio::test]
async fn leaving_the_lists_out_credits_the_commit_the_root_one_names() {
    let (dir, repo) = fixture();
    list(dir.path(), ROOT_LIST, reformatted(&repo));

    let blame = blame_line_two(dir.path(), IgnoreLists::LeftOut)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Leo")]);
}

#[tokio::test]
async fn a_configured_list_that_is_missing_is_refused_in_gits_words() {
    let (dir, repo) = fixture();
    reformatted(&repo);
    configure_list(&repo, "missing-revs");

    let error = blame_line_two(dir.path(), IgnoreLists::Applied)
        .await
        .unwrap_err();

    assert_eq!(error.code, Code::BlameIgnoreList);
    assert!(error.message.contains("missing-revs"), "{}", error.message);
}

#[tokio::test]
async fn a_root_list_git_cannot_read_is_refused_in_gits_words() {
    let (dir, repo) = fixture();
    reformatted(&repo);
    std::fs::write(dir.path().join(ROOT_LIST), "not a commit\n").unwrap();

    let error = blame_line_two(dir.path(), IgnoreLists::Applied)
        .await
        .unwrap_err();

    assert_eq!(error.code, Code::BlameIgnoreList);
}

#[tokio::test]
async fn leaving_the_lists_out_reads_past_a_missing_one() {
    let (dir, repo) = fixture();
    reformatted(&repo);
    configure_list(&repo, "missing-revs");

    let blame = blame_line_two(dir.path(), IgnoreLists::LeftOut)
        .await
        .unwrap();

    assert_eq!(authors(&blame), [(2, 1, "Leo")]);
}

#[tokio::test]
async fn the_first_commit_is_not_taken_for_the_edge_of_history() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\n"))],
        &by("Mia", 100),
        "Retry",
    );

    let blame = blame_at_head(dir.path(), "retry.ts", 1..=1).await;

    assert!(!blame.commits[&blame.runs[0].commit].boundary);
}

#[tokio::test]
async fn the_commit_a_shallow_clone_ends_at_is_marked_as_the_edge_of_history() {
    let (dir, repo) = fixture();
    commit_files_as(&repo, &[("retry.ts", Some("a\n"))], &by("Mia", 100), "Add");
    commit_files_as(&repo, &[("retry.ts", Some("b\n"))], &by("Leo", 200), "Wait");
    let edge = head_commit(&repo);
    std::fs::write(repo.path().join("shallow"), format!("{edge}\n")).unwrap();

    let blame = blame_at_head(dir.path(), "retry.ts", 1..=1).await;

    assert!(blame.commits[&edge.into()].boundary);
}

#[tokio::test]
async fn a_path_the_commit_lacks_is_refused_in_gits_words() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\n"))],
        &by("Mia", 100),
        "Retry",
    );
    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&repo), "gone.ts"),
        lines: std::iter::once(1..=1).collect(),
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    };

    let error = blame(dir.path(), &query).await.unwrap_err();

    assert_eq!(error.code, Code::BlameError);
    assert!(error.message.contains("gone.ts"), "{}", error.message);
}

#[tokio::test]
async fn blames_the_text_as_stored_where_a_replace_ref_stands_in_for_it() {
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

    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&repo), "retry.ts"),
        lines: std::iter::once(3..=3).collect(),
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    };

    // The stand-in has a third line, the stored text does not.
    let error = blame(dir.path(), &query).await.unwrap_err();

    assert!(error.message.contains("only 2 lines"), "{}", error.message);
}

#[tokio::test]
async fn a_partial_clone_blames_without_fetching_what_it_lacks() {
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
    let query = BlameQuery {
        start: HistoryStart::new(
            head_commit(&Repository::open(clone.path()).unwrap()),
            "retry.ts",
        ),
        lines: std::iter::once(1..=1).collect(),
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    };

    let error = blame(clone.path(), &query).await.unwrap_err();

    assert_eq!(error.code, Code::NotDownloaded, "{}", error.message);
    let repo = Repository::open(clone.path()).unwrap();
    assert!(!repo.odb().unwrap().exists(blob));
}

#[tokio::test]
async fn a_partial_clone_names_an_older_file_it_has_not_downloaded() {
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
    let blob = crate::boundary::testing::missing_blob(clone.path(), "HEAD~1", "retry.ts");
    let repo = Repository::open(clone.path()).unwrap();
    let older = repo
        .revparse_single("HEAD~1")
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id();
    let query = BlameQuery {
        start: HistoryStart::new(older, "retry.ts"),
        lines: std::iter::once(1..=1).collect(),
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    };

    // Git says the path is not in the commit, naming no missing object.
    let error = blame(clone.path(), &query).await.unwrap_err();

    assert_eq!(error.code, Code::NotDownloaded, "{}", error.message);
    assert!(!repo.odb().unwrap().exists(blob));
}

#[cfg(unix)]
#[tokio::test]
async fn blames_the_text_as_stored_where_a_textconv_would_rewrite_it() {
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
    repo.config()
        .unwrap()
        .set_str("diff.twice.textconv", "sed p")
        .unwrap();
    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&repo), "retry.ts"),
        lines: std::iter::once(3..=3).collect(),
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    };

    // The textconv prints each line twice, the stored text has two lines.
    let error = blame(dir.path(), &query).await.unwrap_err();

    assert!(error.message.contains("only 2 lines"), "{}", error.message);
}
