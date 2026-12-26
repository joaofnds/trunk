use std::sync::mpsc;

use crate::machines::fixtures::machine::Delta;
use crate::machines::fixtures::pipes::KeptBack;
use crate::machines::fixtures::scripts::HANGS_UP;

pub(crate) fn not_connected_with_a_repository_open() -> Delta {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    delta.told_once(1);

    delta
}

pub(crate) fn did_not_answer_in_time() -> String {
    "it did not answer in time".into()
}

pub(crate) fn tried_while_silent() -> (Delta, mpsc::Receiver<()>) {
    let delta = not_connected_with_a_repository_open();
    delta.goes_silent();
    let over = delta.reconnects_and_is_left_waiting();

    (delta, over)
}

pub(crate) fn connected_again_up_to_its_second_repository() -> (Delta, KeptBack) {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/a").unwrap();
    delta.answer("open_repo", "/b").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/a").unwrap_err();
    delta.told_once(1);
    delta.answers_again();
    delta.keeps_back_the_opening_of("/b");
    let kept = delta.reconnects_up_to_the_opening_kept_back();

    (delta, kept)
}

pub(crate) fn connected_again_while_a_repository_never_opens() -> Delta {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/a").unwrap();
    delta.answer("open_repo", "/b").unwrap();
    delta.never_finishes_the_opening_of("/a");
    delta.answer(HANGS_UP, "/b").unwrap_err();

    delta
}

pub(crate) fn silent_while_connected_again() -> Delta {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.goes_silent();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    delta.wait_for_its_server_to_be_silent();

    delta
}

pub(crate) fn connected_again_up_to_its_first_message() -> (Delta, KeptBack) {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.keeps_back_its_first_message();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    let kept = delta.wait_for_its_first_message_to_be_kept_back();

    (delta, kept)
}
