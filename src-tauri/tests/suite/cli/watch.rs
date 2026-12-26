use serde_json::json;
use trunk_git::commit_id::CommitId;
use trunk_review::reviewdb::ids::ReplyId;
use trunk_review::reviewdb::{drafts, reviews, threads};
use trunk_review::test_review::{Comment, lines_of};

use crate::cli::fixtures::reviewed::Reviewed;
use crate::cli::fixtures::watch_child::WatchChild;

#[test]
fn prints_the_id_of_the_review_that_changed() {
    let repo = Reviewed::new();
    let watch = repo.watch();

    repo.printed_by(&["reply", repo.note.as_str(), "waking the watcher"]);

    assert_eq!(watch.printed.next_line(), Some(repo.sent.to_string()));
}

#[test]
fn prints_the_id_once_for_two_changes_made_together() {
    let repo = Reviewed::new();
    let watch = repo.watch();

    repo.store
        .write(|tx| {
            reviews::rename(tx, &repo.canonical, &repo.sent, "renamed", 900)?;
            threads::edit(tx, &repo.canonical, &repo.note, "reworded", 900)
        })
        .unwrap();

    let printed = watch.printed.next_line();
    repo.comment_in(&repo.unsent, Comment::saying("another review changes"));
    let printed_next = watch.printed.next_line();
    assert_eq!(
        [printed, printed_next],
        [Some(repo.sent.to_string()), Some(repo.unsent.to_string())]
    );
}

mod prints_nothing_when {
    use super::*;

    /// A line that should not have been printed lands before the line of the first reply, or
    /// with it and so before the line of the second. Each is read before the next is written,
    /// since the watch compares two writes at once when they come close together.
    fn assert_two_replies_come_next(repo: &Reviewed, watch: &WatchChild) {
        let replies = ["a visible reply", "and another"];

        let printed = replies.map(|text| {
            repo.printed_by(&["reply", repo.note.as_str(), text]);
            watch.next_event()["text"].clone()
        });

        assert_eq!(printed, replies);
    }

    #[test]
    fn a_comment_is_held() {
        let repo = Reviewed::new();
        let watch = repo.watch_json();

        repo.comment_in(&repo.unsent, Comment::saying("not sent yet").held());

        assert_two_replies_come_next(&repo, &watch);
    }

    #[test]
    fn a_draft_is_saved() {
        let repo = Reviewed::new();
        let watch = repo.watch_json();
        let draft = drafts::Draft {
            text: "typing…".to_string(),
            commit_oid: None,
            lines: lines_of("a.txt", 1..=1),
            whole_file: false,
        };

        drafts::autosave(&repo.store, &repo.canonical, &draft, 700).unwrap();

        assert_two_replies_come_next(&repo, &watch);
    }

    #[test]
    fn the_app_shows_a_reply_for_the_first_time() {
        let repo = Reviewed::new();
        let watch = repo.watch_json();
        repo.printed_by(&["reply", repo.note.as_str(), "an answer"]);
        let answer = ReplyId::from(watch.next_event()["reply"].as_str().unwrap());

        let newly_shown = repo.show_replies(&[answer]);

        assert_eq!(newly_shown, 1, "the store changed");
        assert_two_replies_come_next(&repo, &watch);
    }
}

#[test]
fn as_json_tells_of_a_new_title_before_the_thread_changed_with_it() {
    let repo = Reviewed::new();
    let watch = repo.watch_json();

    repo.store
        .write(|tx| {
            reviews::rename(tx, &repo.canonical, &repo.sent, "renamed", 900)?;
            threads::edit(tx, &repo.canonical, &repo.note, "reworded", 900)
        })
        .unwrap();

    assert_eq!(
        [watch.next_event(), watch.next_event()],
        [
            json!({
                "event": "review_retitled",
                "review": repo.sent,
                "title": "renamed",
            }),
            json!({
                "event": "thread_edited",
                "review": repo.sent,
                "thread": repo.note,
                "text": "reworded",
            }),
        ],
    );
}

mod as_json_tells_the_whole_of {
    use super::*;

    #[test]
    fn a_reply() {
        let repo = Reviewed::new();
        let watch = repo.watch_json();

        repo.printed_by(&["reply", repo.note.as_str(), "here is what I did"]);

        let event = watch.next_event();
        assert_eq!(
            event,
            json!({
                "event": "reply_added",
                "review": repo.sent,
                "thread": repo.note,
                "reply": event["reply"],
                "channel": "agent",
                "text": "here is what I did",
            }),
        );
    }

    #[test]
    fn an_addressed_thread() {
        let repo = Reviewed::new();
        let watch = repo.watch_json();

        repo.printed_by(&["address", repo.note.as_str()]);

        assert_eq!(
            watch.next_event(),
            json!({
                "event": "thread_state_changed",
                "review": repo.sent,
                "thread": repo.note,
                "from": "open",
                "to": "addressed",
            }),
        );
    }

    #[test]
    fn a_new_comment() {
        let repo = Reviewed::new();
        let watch = repo.watch_json();

        let thread = repo.comment(Comment::saying("on a line").on_lines("src/deep/file.rs", 4..=9));

        assert_eq!(
            watch.next_event(),
            json!({
                "event": "thread_added",
                "review": repo.sent,
                "thread": thread,
                "state": "open",
                "text": "on a line",
                "anchor": {
                    "commit_oid": CommitId::repeating('a'),
                    "source": "Diff",
                    "file_path": "src/deep/file.rs",
                    "side": "New",
                    "start_line": 4,
                    "end_line": 9,
                },
            }),
        );
    }
}
