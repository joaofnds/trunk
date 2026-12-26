use serde_json::json;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn list_counts_only_the_threads_the_agent_was_sent() {
    let repo = Reviewed::new();
    repo.comment(Comment::saying("not sent yet").held());

    let listed = repo.printed_by(&["list"]);

    assert!(listed.contains("(1 thread)"), "{listed}");
}

#[test]
fn threads_leaves_out_a_held_comment() {
    let repo = Reviewed::new();
    repo.comment(Comment::saying("not sent yet").held());

    let index = repo.printed_by(&["threads", repo.sent.as_str()]);

    assert_eq!(index, format!("- {} open no target: a note\n", repo.note));
}

#[test]
fn thread_answers_a_held_comment_as_nobodys() {
    let repo = Reviewed::new();
    let held = repo.comment(Comment::saying("not sent yet").held());

    repo.assert_answered_as_nobodys(held.as_str(), &["thread", held.as_str()]);
}

#[test]
fn thread_leaves_out_a_held_reply() {
    let repo = Reviewed::new();
    repo.hold_reply(&repo.note, "not sent yet");

    let thread = repo.printed_by(&["thread", repo.note.as_str()]);

    assert!(thread.contains("a note"), "{thread}");
    assert!(!thread.contains("not sent yet"), "{thread}");
}

#[test]
fn show_leaves_out_a_held_reply() {
    let repo = Reviewed::new();
    repo.hold_reply(&repo.note, "not sent yet");

    let document = repo.printed_by(&["show", repo.sent.as_str()]);

    assert!(document.contains("a note"), "{document}");
    assert!(!document.contains("not sent yet"), "{document}");
}

#[test]
fn watch_reports_a_review_once_its_first_thread_is_sent() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    let thread = repo.comment_in(&repo.unsent, Comment::saying("first word"));

    assert_eq!(
        [watch.next_event(), watch.next_event()],
        [
            json!({
                "event": "review_added",
                "review": repo.unsent,
                "title": "draft in progress",
                "state": "open",
            }),
            json!({
                "event": "thread_added",
                "review": repo.unsent,
                "thread": thread,
                "state": "open",
                "text": "first word",
            }),
        ],
    );
}

#[test]
fn watch_reports_a_held_comment_once_it_is_sent() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    let held = repo.comment(Comment::saying("not sent yet").held());
    repo.printed_by(&["reply", repo.note.as_str(), "seen"]);
    let while_held = watch.next_event();
    repo.send();
    let once_sent = watch.next_event();

    assert_eq!(while_held["text"], "seen");
    assert_eq!(
        once_sent,
        json!({
            "event": "thread_added",
            "review": repo.sent,
            "thread": held,
            "state": "open",
            "text": "not sent yet",
        }),
    );
}
