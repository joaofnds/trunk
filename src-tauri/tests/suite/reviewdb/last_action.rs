//! Whose move a thread waits on: the channel of its latest action. An agent
//! that starts after the reviewer acted has no event to tell it so, and reads
//! this instead of guessing from the order of the replies.

use trunk_review::channel::Channel;

use crate::reviewdb::fixtures::conversation::Conversation;

#[test]
fn a_new_comment_waits_on_the_agent() {
    let thread = Conversation::started();

    assert_eq!(thread.last_action(), Channel::Human);
}

#[test]
fn an_agent_reply_answers_the_comment() {
    let thread = Conversation::started();

    thread.agent_replies(2_000);

    assert_eq!(thread.last_action(), Channel::Agent);
}

#[test]
fn an_agent_claim_after_its_reply_leaves_the_move_with_the_reviewer() {
    let thread = Conversation::started();
    thread.agent_replies(2_000);

    thread.agent_marks_it_addressed(2_001);

    assert_eq!(thread.last_action(), Channel::Agent);
}

#[test]
fn a_human_reply_after_the_agent_reply_waits_on_the_agent() {
    let thread = Conversation::started();
    thread.agent_replies(2_000);

    thread.reviewer_replies(3_000);

    assert_eq!(thread.last_action(), Channel::Human);
}

#[test]
fn a_reopen_with_no_reply_waits_on_the_agent() {
    let thread = Conversation::started();
    thread.agent_replies(2_000);
    thread.agent_marks_it_addressed(2_001);

    thread.reviewer_reopens_it(3_000);

    assert_eq!(thread.last_action(), Channel::Human);
}

#[test]
fn an_edit_after_the_agent_reply_waits_on_the_agent() {
    let thread = Conversation::started();
    thread.agent_replies(2_000);

    thread.reviewer_edits_the_comment(3_000);

    assert_eq!(thread.last_action(), Channel::Human);
}

#[test]
fn a_reply_written_held_before_the_agent_reply_and_sent_after_it_waits_on_the_agent() {
    let thread = Conversation::started();
    thread.reviewer_holds_a_reply(1_500);
    thread.agent_replies(2_000);

    thread.reviewer_sends_what_was_held(3_000);

    assert_eq!(thread.last_action(), Channel::Human);
}

#[test]
fn a_held_reply_the_reviewer_has_not_sent_is_not_yet_an_action() {
    let thread = Conversation::started();
    thread.agent_replies(2_000);

    thread.reviewer_holds_a_reply(3_000);

    assert_eq!(thread.last_action(), Channel::Agent);
}

#[test]
fn a_reviewer_action_in_the_same_second_as_the_agent_reply_waits_on_the_agent() {
    let thread = Conversation::started();
    thread.agent_replies(2_000);

    thread.reviewer_replies(2_000);

    assert_eq!(thread.last_action(), Channel::Human);
}
