use serde_json::json;
use trunk_git::test_repo::git;

use crate::cli::fixtures::reviewed::Reviewed;
use crate::common::context::TestContext;

#[test]
fn a_thread_that_follows_its_replayed_commit_is_reported() {
    let repo = Reviewed::over(
        TestContext::builder()
            .with_a_commit_behind_upstream("a.txt")
            .build(),
    );
    let thread = repo.comment_on_the_fourth_line_of_head();
    let written_on = repo.context.id_of("HEAD");
    let watch = repo.watch_json();
    git(repo.context.repo_path(), &["pull", "--rebase", "--quiet"]);

    repo.follow_rewritten_commits();

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_followed",
            "review": repo.sent,
            "thread": thread,
            "from": written_on,
            "to": repo.context.id_of("HEAD"),
            "start_line": 5,
            "end_line": 5,
        }),
    );
}

#[test]
fn a_thread_whose_lines_changed_too_is_reported_as_followed_before_stale() {
    let repo = Reviewed::over(
        TestContext::builder()
            .with_file("a.txt", "one\ntwo\nthree\nfour\n")
            .with_commit("local adds four")
            .build(),
    );
    repo.comment_on_the_fourth_line_of_head();
    let watch = repo.watch_json();
    repo.context.write("a.txt", "one\ntwo\nthree\nFOUR\n");
    let amend = ["commit", "--quiet", "--all", "--amend", "--no-edit"];
    git(repo.context.repo_path(), &amend);

    repo.follow_rewritten_commits();

    let reported = [watch.next_event(), watch.next_event()];
    assert_eq!(
        reported.map(|event| event["event"].clone()),
        ["thread_followed", "thread_stale_changed"],
    );
}

#[test]
fn a_thread_that_moves_to_a_newer_snapshot_of_uncommitted_work_is_reported() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_an_uncommitted_line();
    let written_on = repo.snapshot("edited");
    let watch = repo.watch_json();
    repo.context.write("b.txt", "edited");

    let newer = repo.snapshot("edited");

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_followed",
            "review": repo.sent,
            "thread": thread,
            "from": written_on,
            "to": newer,
            "start_line": 1,
            "end_line": 1,
        }),
    );
}
