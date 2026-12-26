use serde_json::json;
use trunk_git::commit_id::CommitId;
use trunk_review::target::Target;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn a_comment_on_the_current_file_names_its_file_and_lines_and_repeats_the_code() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    let thread = repo.comment_on_the_first_line();

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_added",
            "review": repo.sent,
            "thread": thread,
            "state": "open",
            "text": "this constant needs a name",
            "content_pin": {
                "file_path": "a.txt",
                "block": "one",
                "ordinal": 0,
                "start_line": 1,
                "end_line": 1,
            },
        }),
    );
}

#[test]
fn a_comment_on_the_whole_file_leaves_out_the_code() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    let thread = repo.comment_on_the_whole_file();

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_added",
            "review": repo.sent,
            "thread": thread,
            "state": "open",
            "text": "split this file up",
            "content_pin": { "file_path": "a.txt", "start_line": 1, "end_line": 3 },
            "whole_file": true,
        }),
    );
}

#[test]
fn a_comment_on_a_commit_names_only_the_commit() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();
    let commit = CommitId::repeating('c');

    let thread = repo.comment(Comment::saying("about the commit").on(Target::Commit(commit)));

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_added",
            "review": repo.sent,
            "thread": thread,
            "state": "open",
            "text": "about the commit",
            "commit_oid": commit,
        }),
    );
}

#[test]
fn a_comment_on_nothing_names_no_location() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    let thread = repo.comment(Comment::saying("about nothing in particular"));

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_added",
            "review": repo.sent,
            "thread": thread,
            "state": "open",
            "text": "about nothing in particular",
        }),
    );
}
