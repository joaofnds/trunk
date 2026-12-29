use std::io::Write;
use std::process::Stdio;

use trunk_review::channel::Channel;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::binary::{printed, spawn_review, wait_or_kill};
use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn posts_the_reply_as_the_agents() {
    let repo = Reviewed::new();

    let printed = repo.printed_by(&["reply", repo.note.as_str(), "done, see the new commit"]);

    let [reply] = repo.replies_to(&repo.note).try_into().unwrap();
    assert_eq!(reply.text, "done, see the new commit");
    assert_eq!(reply.channel, Channel::Agent);
    assert_eq!(
        printed,
        format!("replied to {} as agent ({})\n", repo.note, reply.id)
    );
}

#[test]
fn reads_the_text_from_stdin() {
    let repo = Reviewed::new();
    let args = ["reply", repo.note.as_str(), "--stdin"];
    let mut child = spawn_review(&repo.context, &args, Stdio::piped());

    let mut input = child.stdin.take().unwrap();
    input.write_all(b"multi\nline\nreply").unwrap();
    drop(input);
    printed(wait_or_kill(child));

    let [reply] = repo.replies_to(&repo.note).try_into().unwrap();
    assert_eq!(reply.text, "multi\nline\nreply");
}

#[test]
fn two_replies_at_once_both_land() {
    let repo = Reviewed::new();
    let start = |text| {
        let args = ["reply", repo.note.as_str(), text];
        spawn_review(&repo.context, &args, Stdio::null())
    };

    let (first, second) = (start("first writer"), start("second writer"));
    printed(wait_or_kill(first));
    printed(wait_or_kill(second));

    let mut landed: Vec<String> = repo
        .replies_to(&repo.note)
        .into_iter()
        .map(|reply| reply.text)
        .collect();
    landed.sort();
    assert_eq!(landed, ["first writer", "second writer"]);
}

#[test]
fn answers_a_thread_of_an_unsent_review_as_nobodys() {
    let repo = Reviewed::new();
    let unsent = repo.comment_in(&repo.unsent, Comment::saying("not sent").held());

    repo.assert_answered_as_nobodys(unsent.as_str(), &["reply", unsent.as_str(), "hello"]);
}
