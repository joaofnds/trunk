use crate::machines::fixtures::machine::Delta;
use crate::machines::fixtures::scripts::HANGS_UP;

pub(super) fn heard_after_closing_with(closes: &str) -> Vec<String> {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(closes, "/repository").unwrap();
    delta.answer(HANGS_UP, "/other").unwrap_err();

    delta.answer("get_status", "/other").unwrap();

    delta.heard().split_off(5)
}
