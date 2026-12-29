use trunk_review::channel::Channel;
use trunk_review::thread_state::ThreadState;

use super::{ThreadChain, agent_actions};
use crate::cli::review::fixture::{Printed, lines_of_a_diff, thread_on};
use crate::cli::review::json;

#[test]
fn an_open_thread_takes_a_reply_and_a_claim() {
    assert_eq!(agent_actions(ThreadState::Open), "reply, address");
}

#[test]
fn an_addressed_thread_takes_a_reply() {
    assert_eq!(agent_actions(ThreadState::Addressed), "reply");
}

#[test]
fn a_done_thread_takes_a_reply() {
    assert_eq!(agent_actions(ThreadState::Done), "reply");
}

#[test]
fn a_dismissed_thread_takes_a_reply() {
    assert_eq!(agent_actions(ThreadState::Dismissed), "reply");
}

#[test]
fn a_thread_prints_what_its_comment_is_about_before_its_replies() {
    let Printed {
        target,
        json: place,
    } = lines_of_a_diff();
    let thread = thread_on(target);

    let printed = json::line(&ThreadChain::of(&thread, &[], Channel::Human)).unwrap();

    let expected = format!(
        r#"{{"review":"R","thread":"T","state":"open","stale":false,"text":"why"{place},"channel":"human","replies":[],"allowed_transitions":["addressed"],"last_action":"human"}}"#
    );
    assert_eq!(printed, expected + "\n");
}
