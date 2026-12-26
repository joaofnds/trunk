use serde_json::json;

use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn a_thread_that_goes_stale_is_reported() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_an_uncommitted_line();
    let watch = repo.watch_json();

    repo.edit_and_recheck("edited again");

    assert_eq!(
        watch.next_event(),
        json!({
            "event": "thread_stale_changed",
            "review": repo.sent,
            "thread": thread,
            "stale": true,
        }),
    );
}

#[test]
fn a_review_goes_stale_with_its_last_open_thread() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_an_uncommitted_line();
    repo.settle(&repo.note);
    let watch = repo.watch_json();

    repo.edit_and_recheck("edited again");

    assert_eq!(
        [watch.next_event(), watch.next_event()],
        [
            json!({
                "event": "review_state_changed",
                "review": repo.sent,
                "from": "open",
                "to": "stale",
            }),
            json!({
                "event": "thread_stale_changed",
                "review": repo.sent,
                "thread": thread,
                "stale": true,
            }),
        ],
    );
}
