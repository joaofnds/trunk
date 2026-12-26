use serde_json::json;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn a_deleted_reply_is_reported() {
    let repo = Reviewed::new();
    let reply = repo.reply(&repo.note, "sent by mistake");
    let watch = repo.watch_json();

    repo.delete_reply(&reply);

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "reply_deleted",
            "review": repo.sent,
            "thread": repo.note,
            "reply": reply,
        }),
    );
}

#[test]
fn a_deleted_thread_is_reported() {
    let repo = Reviewed::new();
    repo.comment(Comment::saying("one that stays"));
    let watch = repo.watch_json();

    repo.delete_thread(&repo.note);

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_deleted",
            "review": repo.sent,
            "thread": repo.note,
        }),
    );
}

#[test]
fn a_review_is_gone_once_its_last_sent_thread_is_deleted() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    repo.delete_thread(&repo.note);

    assert_eq!(
        watch.next_event(),
        json!({ "event": "review_deleted", "review": repo.sent }),
    );
}

#[test]
fn an_archived_review_is_reported() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    repo.archive();

    assert_eq!(
        watch.next_event(),
        json!({ "event": "review_archived", "review": repo.sent }),
    );
}

#[test]
fn an_unarchived_review_is_reported_again_with_its_threads() {
    let repo = Reviewed::new();
    repo.archive();
    let watch = repo.watch_json();

    repo.unarchive();

    assert_eq!(
        [watch.next_event(), watch.next_event()],
        [
            json!({
                "event": "review_added",
                "review": repo.sent,
                "title": "ready for reading",
                "state": "open",
            }),
            json!({
                "event": "thread_added",
                "review": repo.sent,
                "thread": repo.note,
                "state": "open",
                "text": "a note",
            }),
        ],
    );
}
