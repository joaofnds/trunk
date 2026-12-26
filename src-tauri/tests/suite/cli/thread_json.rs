use serde_json::json;
use trunk_git::commit_id::CommitId;

use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn threads_prints_an_object_for_each_thread() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_the_whole_file();

    let printed = repo.printed_as_json_by(&["threads", repo.sent.as_str(), "--json"]);

    assert_eq!(
        printed,
        [
            json!({
                "review": repo.sent,
                "thread": repo.note,
                "state": "open",
                "stale": false,
                "text": "a note",
            }),
            json!({
                "review": repo.sent,
                "thread": thread,
                "state": "open",
                "stale": false,
                "text": "split this file up",
                "content_pin": { "file_path": "a.txt", "start_line": 1, "end_line": 3 },
                "whole_file": true,
            }),
        ],
    );
}

#[test]
fn thread_prints_the_whole_conversation() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_a_line("please rename this\nand mind the second line");
    let reply = repo.agent_reply(&thread, "renamed it");

    let printed = repo.printed_as_json_by(&["thread", thread.as_str(), "--json"]);

    assert_eq!(
        printed,
        [json!({
            "review": repo.sent,
            "thread": thread,
            "state": "open",
            "stale": false,
            "text": "please rename this\nand mind the second line",
            "anchor": {
                "commit_oid": CommitId::repeating('a'),
                "source": "Diff",
                "file_path": "a.txt",
                "side": "New",
                "start_line": 3,
                "end_line": 5,
            },
            "channel": "human",
            "excerpt": "let four = 4;",
            "replies": [{ "reply": reply, "channel": "agent", "text": "renamed it" }],
            "allowed_transitions": ["addressed"],
            "last_action": "agent",
        })],
    );
}

#[test]
fn thread_says_the_reviewer_acted_last_once_they_settle_it() {
    let repo = Reviewed::new();
    repo.agent_reply(&repo.note, "an answer");
    repo.settle(&repo.note);

    let printed = repo.printed_as_json_by(&["thread", repo.note.as_str(), "--json"]);

    assert_eq!(printed[0]["last_action"], "human");
}

#[test]
fn thread_reads_the_same_once_the_app_has_shown_its_reply() {
    let repo = Reviewed::new();
    let reply = repo.agent_reply(&repo.note, "an answer");
    let args = ["thread", repo.note.as_str(), "--json"];
    let before = repo.printed_by(&args);

    let newly_shown = repo.show_replies(&[reply]);

    assert_eq!(newly_shown, 1, "the store changed");
    assert_eq!(repo.printed_by(&args), before);
}
