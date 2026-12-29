mod sent_threads;
mod stored_threads;

use serde_json::json;
use trunk_review::target::Scope;

use super::*;
use sent_threads::{place, sent};
use stored_threads::{anchor, pin, stored};

const COMMENTED_AT: i64 = 1_234;

#[test]
fn a_thread_is_sent_with_everything_the_store_holds_of_it() {
    let target = Target::Diff {
        anchor: anchor(),
        scope: Scope::Lines,
    };

    let sent = sent(stored(target));

    assert_eq!(
        sent,
        json!({
            "id": "T",
            "review_id": "R",
            "text": "why",
            "anchor": anchor(),
            "cached_excerpt": "plain",
            "commit_oid": null,
            "content_pin": null,
            "resolved_start_line": 4,
            "state": "open",
            "stale": true,
            "channel": "human",
            "pending": true,
            "whole_file": false,
            "batch_held": false,
            "allowed_transitions": ["done", "dismissed"],
            "text_html": { "markup": "<p>why</p>\n" },
            "folded_text": "why",
            "excerpt_spans": [[{ "start": 0, "end": 5, "syntax_class": "", "emphasized": false }]],
            "replies": [],
            "history": [],
            "follows": [],
            "created_at": COMMENTED_AT,
        })
    );
}

#[test]
fn a_done_thread_offers_only_reopening() {
    let mut done = stored(Target::None);
    done.thread.state = ThreadState::Done;

    let sent = sent(done);

    assert_eq!(sent["allowed_transitions"], json!(["open"]));
}

#[test]
fn a_thread_says_its_review_holds_a_batch() {
    let rendered = RenderedThread::of(stored(Target::None), Batch { held: true });

    assert!(rendered.batch_held);
}

#[test]
fn a_note_on_a_commit_is_sent_with_the_commit() {
    let oid = CommitId::repeating('c');

    let place = place(Target::Commit(oid));

    assert_eq!(place, json!([null, oid, null, false]));
}

#[test]
fn a_comment_on_a_whole_current_file_is_sent_with_its_pin() {
    let place = place(Target::CurrentFile {
        pin: pin(),
        scope: Scope::WholeFile,
    });

    assert_eq!(place, json!([null, null, pin(), true]));
}

#[test]
fn a_reply_a_state_change_and_a_follow_are_sent_with_their_thread() {
    let mut answered = stored(Target::None);
    answered.replies.push(Reply {
        id: ReplyId::from("P"),
        thread_id: ThreadId::from("T"),
        text: "because".to_owned(),
        channel: Channel::Agent,
        created_at: 1_300,
        pending: false,
        seen: false,
    });
    answered.history.push(StateChange {
        state: ThreadState::Addressed,
        channel: Channel::Agent,
        commit: None,
        created_at: 1_301,
    });
    answered.follows.push(Followed {
        from: CommitId::repeating('a'),
        to: CommitId::repeating('b'),
        created_at: 1_302,
    });

    let sent = sent(answered);

    assert_eq!(
        sent["replies"],
        json!([{
            "id": "P",
            "text": "because",
            "text_html": { "markup": "<p>because</p>\n" },
            "channel": "agent",
            "created_at": 1_300,
            "pending": false,
            "seen": false,
        }])
    );
    assert_eq!(
        sent["history"],
        json!([{ "state": "addressed", "channel": "agent", "commit": null, "created_at": 1_301 }])
    );
    assert_eq!(
        sent["follows"],
        json!([{
            "from": CommitId::repeating('a'),
            "to": CommitId::repeating('b'),
            "created_at": 1_302,
        }])
    );
}
